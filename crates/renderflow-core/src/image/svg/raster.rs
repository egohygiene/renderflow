//! Native raster adapter over the pinned renderer; no file/resource resolution.
use std::io::{BufReader, Cursor};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
use anyhow::{ensure, Context, Result};
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Serialize};
use crate::process::ProcessCancellationToken;
use super::admission::{inspect_document, parse_document, RootGeometry};
use super::{RasterFit, RasterSettings};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RasterGeometry {
    pub source_width: f64,
    pub source_height: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub translate_x: f64,
    pub translate_y: f64,
}
pub fn plan(bytes: &[u8], settings: &RasterSettings) -> Result<RasterGeometry> {
    settings.validate()?;
    let document = parse_document(bytes)?;
    let root=inspect_document(&document)?;
    let axes=geometry_axes(&root);
    validate_renderer_transforms(document.root_element(),[1.0,0.0,0.0,1.0,0.0,0.0],tiny_skia::Transform::default(),axes)?;
    for node in document.descendants().filter(roxmltree::Node::is_element) {
        ensure!(!matches!(node.tag_name().name(), "use" | "clipPath" | "radialGradient")
            && node.attribute("clip-path").is_none(),
            "svg.raster.subset: use, clipping, radial gradients and inherited resources are not supported by the initial raster profile");
    }
    validate_linear_gradients(&document)?;
    validate_renderer_geometry(&document,&root)?;
    geometry(&root, settings)
}
fn geometry(root: &RootGeometry, settings: &RasterSettings) -> Result<RasterGeometry> {
    let (width, height) = match (root.width, root.height, root.view_box) {
        (Some(width), Some(height), _) => (width, height),
        (None, None, Some([_,_,width,height])) => (width,height),
        _ => anyhow::bail!("svg.raster.geometry: provide both explicit root dimensions or a valid viewBox with both dimensions omitted"),
    };
    let sx = f64::from(settings.width) / width;
    let sy = f64::from(settings.height) / height;
    let (scale_x,scale_y) = match settings.fit {
        RasterFit::Contain => (sx.min(sy),sx.min(sy)),
        RasterFit::Cover => (sx.max(sy),sx.max(sy)),
        RasterFit::Stretch => (sx,sy),
    };
    let value = RasterGeometry { source_width:width, source_height:height, scale_x,scale_y,
        translate_x:(f64::from(settings.width)-width*scale_x)/2.0,
        translate_y:(f64::from(settings.height)-height*scale_y)/2.0 };
    ensure!([value.source_width,value.source_height,value.scale_x,value.scale_y,value.translate_x,value.translate_y]
        .iter().all(|value| value.is_finite() && value.abs() <= 1e15),
        "svg.raster.geometry: derived transform exceeds numeric bounds");
    Ok(value)
}
pub fn render(bytes: &[u8], settings: &RasterSettings, expected: &RasterGeometry,
              cancellation: &ProcessCancellationToken) -> Result<Vec<u8>> {
    ensure!(!cancellation.is_cancelled(), "svg.raster.cancelled: operation cancelled before parsing");
    ensure!(plan(bytes,settings)? == *expected, "svg.raster.plan_changed: input/settings no longer match frozen geometry");
    let failed = Arc::new(AtomicBool::new(false));
    let data_failed = failed.clone();
    let string_failed = failed.clone();
    let mut options = usvg::Options::default();
    options.dpi = 96.0;
    options.resources_dir = None;
    options.image_href_resolver = usvg::ImageHrefResolver {
        resolve_data:Box::new(move |_,_,_| {data_failed.store(true,Ordering::Relaxed);None}),
        resolve_string:Box::new(move |_,_| {string_failed.store(true,Ordering::Relaxed);None}),
    };
    let tree = usvg::Tree::from_data(bytes,&options).context("svg.raster.parse: admitted SVG could not be rendered")?;
    ensure!(!failed.load(Ordering::Relaxed), "svg.raster.resource: resource resolution was refused");
    ensure!((f64::from(tree.size().width())-expected.source_width).abs() <= expected.source_width*1e-5+0.001
        && (f64::from(tree.size().height())-expected.source_height).abs() <= expected.source_height*1e-5+0.001,
        "svg.raster.viewport: renderer viewport disagrees with explicit source geometry");
    let transform = tiny_skia::Transform::from_row(expected.scale_x as f32,0.0,0.0,expected.scale_y as f32,
        expected.translate_x as f32,expected.translate_y as f32);
    crate::composition::validate_svg_raster_tree(&tree,transform,settings.width,settings.height)?;
    ensure!(!cancellation.is_cancelled(), "svg.raster.cancelled: operation cancelled before rendering");
    let mut pixmap = tiny_skia::Pixmap::new(settings.width,settings.height)
        .context("svg.raster.allocation: bounded raster allocation failed")?;
    if let Some(color) = settings.background.strip_prefix('#') {
        pixmap.fill(tiny_skia::Color::from_rgba8(u8::from_str_radix(&color[0..2],16)?,
            u8::from_str_radix(&color[2..4],16)?,u8::from_str_radix(&color[4..6],16)?,255));
    }
    resvg::render(&tree,transform,&mut pixmap.as_mut());
    ensure!(!cancellation.is_cancelled(), "svg.raster.cancelled: operation cancelled after rendering");
    let rgba = pixmap.take_demultiplied();
    let output = encode(&rgba,settings)?;
    validate_output(&output,settings)?;
    Ok(output)
}
fn encode(rgba:&[u8],settings:&RasterSettings)->Result<Vec<u8>> {
    ensure!(rgba.len() as u64 == u64::from(settings.width)*u64::from(settings.height)*4,
        "svg.raster.pixel_buffer: unexpected pixel buffer size");
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output,settings.width,settings.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_filter(png::Filter::Sub);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let ppm = (settings.dpi * 10_000 + 127) / 254;
        encoder.set_pixel_dims(Some(png::PixelDimensions{xppu:ppm,yppu:ppm,unit:png::Unit::Meter}));
        for (key,value) in &settings.metadata { encoder.add_itxt_chunk(key.clone(),value.clone())?; }
        let mut writer = encoder.write_header()?;
        writer.write_image_data(rgba)?;
        writer.finish()?;
    }
    ensure!(output.len() <= 64*1024*1024, "svg.raster.output_budget: PNG exceeds64MiB");
    Ok(output)
}
pub fn validate_output(bytes:&[u8],settings:&RasterSettings)->Result<()> {
    settings.validate()?;
    ensure!(bytes.len() <= 64*1024*1024,"svg.raster.output_budget: PNG exceeds64MiB");
    let decoder = png::Decoder::new_with_limits(BufReader::new(Cursor::new(bytes)),png::Limits{bytes:64*1024*1024});
    let mut reader = decoder.read_info().context("svg.raster.png: invalid PNG")?;
    ensure!(reader.info().width == settings.width && reader.info().height == settings.height
        && reader.info().color_type == png::ColorType::Rgba && reader.info().bit_depth == png::BitDepth::Eight
        && reader.info().animation_control.is_none() && reader.info().frame_control.is_none(),
        "svg.raster.png: output canvas/pixel/animation contract differs");
    let length = reader.output_buffer_size().context("svg.raster.png: output size overflow")?;
    ensure!(length <= 64*1024*1024,"svg.raster.png: decoded output exceeds64MiB");
    let mut rgba = vec![0;length];
    let info = reader.next_frame(&mut rgba)?;
    ensure!(info.buffer_size() == length,"svg.raster.png: incomplete pixel buffer");
    reader.finish()?;
    ensure!(encode(&rgba,settings)? == bytes,
        "svg.raster.png: PNG bytes/chunks/metadata differ from the declared canonical encoder policy");
    Ok(())
}

fn geometry_axes(root:&RootGeometry)->[f64;2] {
    root.view_box.map(|value|[value[2],value[3]])
        .or_else(||root.width.zip(root.height).map(|(width,height)|[width,height])).unwrap_or([1.0,1.0])
}
fn geometry_reference(root:&RootGeometry)->f64 {
    let axes=geometry_axes(root);axes[0].min(axes[1])
}
fn validate_renderer_transforms(node:roxmltree::Node<'_,'_>,parent:[f64;6],parent_actual:tiny_skia::Transform,axes:[f64;2])->Result<()> {
    let local=if let Some(value)=node.attribute("transform") {
        let value=value.parse::<svgtypes::Transform>().context("svg.raster.transform: cannot compose transform list")?;
        [value.a,value.b,value.c,value.d,value.e,value.f]
    }else{[1.0,0.0,0.0,1.0,0.0,0.0]};
    let local_actual=tiny_skia::Transform::from_row(local[0] as f32,local[1] as f32,local[2] as f32,
        local[3] as f32,local[4] as f32,local[5] as f32);
    validate_renderer_transform(local,local_actual,axes)?;
    // Match SVG's parent * local affine composition, observing the provider's
    // f32 concatenation as well as the original f64 intent. A nested pair can
    // lose translation even when both local transforms round-trip exactly.
    let combined=[
        parent[0]*local[0]+parent[2]*local[1],
        parent[1]*local[0]+parent[3]*local[1],
        parent[0]*local[2]+parent[2]*local[3],
        parent[1]*local[2]+parent[3]*local[3],
        parent[0]*local[4]+parent[2]*local[5]+parent[4],
        parent[1]*local[4]+parent[3]*local[5]+parent[5],
    ];
    let combined_actual=parent_actual.pre_concat(local_actual);
    validate_renderer_transform(combined,combined_actual,axes)?;
    for child in node.children().filter(roxmltree::Node::is_element) {
        validate_renderer_transforms(child,combined,combined_actual,axes)?;
    }
    Ok(())
}
fn validate_renderer_transform(value:[f64;6],transform:tiny_skia::Transform,axes:[f64;2])->Result<()> {
    let reference=axes[0].min(axes[1]);
    renderer_arithmetic_budget(&[value[4]],axes[0])?;
    renderer_arithmetic_budget(&[value[5]],axes[1])?;
    ensure!(value.into_iter().all(|number|number.is_finite()&&number.abs()<=10_000_000.0),
        "svg.raster.transform: composed transform exceeds renderer profile bounds");
    ensure!(transform.is_valid(),"svg.raster.transform: composed transform cannot be retained by the pinned f32 renderer");
    let actual=[transform.sx,transform.ky,transform.kx,transform.sy,transform.tx,transform.ty];
    for index in 0..4 {
        ensure!((f64::from(actual[index])-value[index]).abs()<=value[index].abs().max(1.0)*0.000001,
            "svg.raster.precision: composed transform coefficients exceed the f32 approximation profile");
    }
    ensure!((f64::from(transform.tx)-value[4]).abs()<=reference*0.00001
        && (f64::from(transform.ty)-value[5]).abs()<=reference*0.00001,
        "svg.raster.precision: local or cumulative translation exceeds the source-extent precision profile");
    let determinant=f64::from(transform.sx)*f64::from(transform.sy)-f64::from(transform.kx)*f64::from(transform.ky);
    ensure!(determinant.is_finite() && determinant!=0.0,"svg.raster.transform: singular composed transform is unsupported");
    let inverse=transform.invert().context("svg.raster.transform: composed transform has no renderer inverse")?;
    ensure!([inverse.sx,inverse.sy,inverse.kx,inverse.ky,inverse.tx,inverse.ty].into_iter().all(f32::is_finite),
        "svg.raster.transform: composed transform has a nonfinite renderer inverse");
    Ok(())
}

fn validate_renderer_geometry(document:&roxmltree::Document<'_>,root:&RootGeometry)->Result<()> {
    let axes=geometry_axes(root);
    if let Some(view_box)=root.view_box { renderer_box(view_box,axes)?; }
    if let (Some(width),Some(height))=(root.width,root.height) { renderer_box([0.0,0.0,width,height],[width,height])?; }
    let reference=geometry_reference(root);
    let mut points=std::collections::BTreeMap::new();
    for node in document.descendants().filter(roxmltree::Node::is_element) {
        let number=|name:&str,default:f64|->Result<f64> {
            node.attribute(name).map(|value|value.parse::<f64>().context("svg.raster.number: expected user-unit geometry"))
                .unwrap_or(Ok(default))
        };
        match node.tag_name().name() {
            "rect"=>renderer_box([number("x",0.0)?,number("y",0.0)?,number("width",0.0)?,number("height",0.0)?],axes)?,
            "circle"=>{let radius=number("r",0.0)?;renderer_box([number("cx",0.0)?-radius,number("cy",0.0)?-radius,2.0*radius,2.0*radius],axes)?;}
            "ellipse"=>{let rx=number("rx",0.0)?;let ry=number("ry",0.0)?;renderer_box([number("cx",0.0)?-rx,number("cy",0.0)?-ry,2.0*rx,2.0*ry],axes)?;}
            "line"=>{
                renderer_point((number("x1",0.0)?,number("y1",0.0)?),reference,axes,&mut points)?;
                renderer_point((number("x2",0.0)?,number("y2",0.0)?),reference,axes,&mut points)?;
            }
            "path"=>if let Some(data)=node.attribute("d") {
                use svgtypes::SimplePathSegment;
                let mut count=0usize;
                for part in svgtypes::SimplifyingPathParser::from(data) {
                    count+=1;ensure!(count<=65_536,"svg.raster.path: simplified path exceeds its bound");
                    match part.context("svg.raster.path: cannot simplify source geometry")? {
                        SimplePathSegment::MoveTo{x,y}|SimplePathSegment::LineTo{x,y}=>renderer_point((x,y),reference,axes,&mut points)?,
                        SimplePathSegment::CurveTo{x1,y1,x2,y2,x,y}=>{
                            renderer_point((x1,y1),reference,axes,&mut points)?;
                            renderer_point((x2,y2),reference,axes,&mut points)?;
                            renderer_point((x,y),reference,axes,&mut points)?;
                        }
                        SimplePathSegment::Quadratic{x1,y1,x,y}=>{
                            renderer_point((x1,y1),reference,axes,&mut points)?;
                            renderer_point((x,y),reference,axes,&mut points)?;
                        }
                        SimplePathSegment::ClosePath=>{}
                    }
                }
            },
            "polyline"|"polygon"=>if let Some(data)=node.attribute("points") {
                let numbers=svgtypes::NumberListParser::from(data).collect::<std::result::Result<Vec<_>,_>>()?;
                for pair in numbers.chunks_exact(2) { renderer_point((pair[0],pair[1]),reference,axes,&mut points)?; }
            },
            _=>{}
        }
    }
    Ok(())
}
fn renderer_box(original:[f64;4],axes:[f64;2])->Result<()> {
    let [x,y,width,height]=original;
    renderer_arithmetic_budget(&[x,x+width],axes[0])?;
    renderer_arithmetic_budget(&[y,y+height],axes[1])?;
    let [left,top,w,h]=original.map(|value|value as f32);
    let right=left+w;let bottom=top+h;
    ensure!(original.iter().all(|value|value.is_finite()) && width>0.0 && height>0.0
        && [left,top,w,h,right,bottom].into_iter().all(f32::is_finite)
        && right>left && bottom>top,"svg.raster.precision: source bounds collapse in the pinned f32 renderer");
    let tolerance=width.min(height)*0.0001;
    ensure!((f64::from(left)-x).abs()<=tolerance && (f64::from(top)-y).abs()<=tolerance
        && (f64::from(right-left)-width).abs()<=width*0.0001
        && (f64::from(bottom-top)-height).abs()<=height*0.0001,
        "svg.raster.precision: source bounds exceed the declared f32 approximation profile");
    Ok(())
}
fn renderer_point(point:(f64,f64),reference:f64,axes:[f64;2],points:&mut std::collections::BTreeMap<(u32,u32),(f64,f64)>)->Result<()> {
    let (x,y)=point;let converted=(x as f32,y as f32);
    renderer_arithmetic_budget(&[x],axes[0])?;
    renderer_arithmetic_budget(&[y],axes[1])?;
    ensure!([x,y].into_iter().all(|value|value.is_finite()&&value.abs()<=10_000_000.0)
        && converted.0.is_finite() && converted.1.is_finite()
        && (f64::from(converted.0)-x).abs()<=reference*0.00001
        && (f64::from(converted.1)-y).abs()<=reference*0.00001,
        "svg.raster.precision: absolute path/point geometry exceeds the renderer approximation profile");
    // Normalize signed zero: the renderer treats both signs as the same point.
    let key=(if converted.0==0.0{0}else{converted.0.to_bits()},if converted.1==0.0{0}else{converted.1.to_bits()});
    if let Some(previous)=points.insert(key,point) {
        ensure!(previous==point,"svg.raster.precision: distinct source points collapse to one renderer point");
    }
    ensure!(points.len()<=196_608,"svg.raster.precision: excessive simplified geometry");
    Ok(())
}

fn renderer_arithmetic_budget(values:&[f64],reference:f64)->Result<()> {
    let magnitude=values.iter().fold(reference,|largest,value|largest.max(value.abs()));
    ensure!(magnitude.is_finite() && reference.is_finite() && reference>0.0
        && 4.0*f64::from(f32::EPSILON)*magnitude<=reference*0.00001,
        "svg.raster.precision: coordinate magnitude relative to source extent exceeds the f32 arithmetic profile");
    Ok(())
}

/// Finite SVG paint subset: self-contained object-bounding-box linear gradients.
fn validate_linear_gradients(document:&roxmltree::Document<'_>)->Result<()> {
    for stop in document.descendants().filter(|n|n.is_element()&&n.tag_name().name()=="stop") {
        ensure!(stop.parent_element().is_some_and(|p|p.tag_name().name()=="linearGradient"),
            "svg.raster.gradient: stops must belong to an admitted linear gradient");
    }
    for node in document.descendants().filter(|n|n.is_element()&&n.tag_name().name()=="linearGradient") {
        ensure!(node.attribute("href").is_none()
            &&node.attribute(("http://www.w3.org/1999/xlink","href")).is_none()
            &&node.attribute("gradientTransform").is_none()
            &&node.attribute("gradientUnits").is_none_or(|v|v=="objectBoundingBox")
            &&node.attribute("spreadMethod").is_none_or(|v|v=="pad"),
            "svg.raster.gradient: only independent objectBoundingBox linear gradients with pad spreading are supported");
        let coordinate=|name:&str,default:f64|->Result<f64> {
            let Some(value)=node.attribute(name) else{return Ok(default);};
            let number=if let Some(n)=value.strip_suffix('%') {n.parse::<f64>()?/100.0}else{value.parse::<f64>()?};
            ensure!(number.is_finite()&&(0.0..=1.0).contains(&number)
                &&(number==0.0||number as f32!=0.0),
                "svg.raster.gradient: coordinates need a finite representable unit interval");
            Ok(number)
        };
        let x1=coordinate("x1",0.0)?;let y1=coordinate("y1",0.0)?;
        let x2=coordinate("x2",1.0)?;let y2=coordinate("y2",0.0)?;
        ensure!((x1 as f32,y1 as f32)!=(x2 as f32,y2 as f32),
            "svg.raster.gradient: gradient endpoints collapse in the renderer");
        let stops=node.children().filter(|n|n.is_element()&&n.tag_name().name()=="stop").count();
        ensure!((2..=256).contains(&stops),"svg.raster.gradient: use2..256 explicit stops");
    }
    Ok(())
}
