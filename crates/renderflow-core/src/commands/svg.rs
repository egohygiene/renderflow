//! Thin CLI over the public frozen SVG SDK; no alternate renderer or publisher.
use anyhow::{ensure,Context,Result};
use crate::cli::{SvgCommands,SvgRasterArguments,SvgViewportArguments};
use crate::image::svg::{self,RasterFit,RasterSettings,SvgOperation,SvgRequest,SvgLimits,
    ViewportAspect,ViewportDimension,ViewportSettings,ViewportUnit};
use crate::process::ProcessCancellationToken;

pub fn run(command:SvgCommands)->Result<()> {
    match command {
        SvgCommands::Raster(arguments)=>raster(arguments),
        SvgCommands::Viewport(arguments)=>viewport(arguments),
    }
}
fn raster(arguments:SvgRasterArguments)->Result<()> {
    let (width,height)=match (arguments.width,arguments.height,arguments.preset.is_some()) {
        (Some(width),Some(height),_) => (width,height),
        (None,None,true) => (1200,600),
        _ => anyhow::bail!("svg.raster.dimensions: supply both --width/--height or --preset social-card"),
    };
    let mut settings=RasterSettings{width,height,
        fit:match arguments.fit.as_str() {
            "contain"=>RasterFit::Contain,"cover"=>RasterFit::Cover,"stretch"=>RasterFit::Stretch,
            _=>anyhow::bail!("svg.raster.fit: unsupported fit"),
        },background:arguments.background,dpi:arguments.dpi,metadata:Default::default()};
    for value in arguments.metadata {
        let (key,value)=value.split_once('=').context("svg.raster.metadata: use KEY=VALUE")?;
        ensure!(settings.metadata.insert(key.to_owned(),value.to_owned()).is_none(),"svg.raster.metadata: duplicate key");
    }
    settings.validate()?;
    let resolved=svg::resolve(SvgRequest{input:arguments.input.into(),
        operation:SvgOperation::Raster{settings},output_name:arguments.output_name},SvgLimits::default())?;
    if arguments.dry_run {
        println!("{}",serde_json::to_string_pretty(resolved.plan())?);
    } else {
        let manifest=svg::execute(&resolved,std::path::Path::new(&arguments.output_directory),&ProcessCancellationToken::new())?;
        println!("{}",serde_json::to_string_pretty(&manifest)?);
    }
    Ok(())
}

fn viewport(arguments: SvgViewportArguments) -> Result<()> {
    let (width,height)=match (arguments.width,arguments.height,arguments.preset.as_deref()) {
        (Some(width),Some(height),_) => (width,height),
        (None,None,Some("icon-64")) => (64.0,64.0),
        (None,None,Some("tile-512")) => (512.0,512.0),
        _ => anyhow::bail!("svg.viewport.dimensions: supply both --width/--height or a named square preset"),
    };
    let unit=match arguments.unit.as_str() {
        "px"=>ViewportUnit::Px,
        "user-units"=>ViewportUnit::UserUnits,
        _=>anyhow::bail!("svg.viewport.unit: use px or user-units"),
    };
    let source_view_box=arguments.source_view_box.map(|values|
        <[f64;4]>::try_from(values).map_err(|_|anyhow::anyhow!("svg.viewport.view_box: supply exactly four numbers"))
    ).transpose()?;
    let settings=ViewportSettings {
        width:ViewportDimension{value:width,unit},
        height:ViewportDimension{value:height,unit},
        source_view_box,
        aspect:ViewportAspect::try_from(arguments.aspect).map_err(anyhow::Error::msg)?,
    };
    settings.validate()?;
    let resolved=svg::resolve(SvgRequest{input:arguments.input.into(),
        operation:SvgOperation::Viewport{settings},output_name:arguments.output_name},SvgLimits::default())?;
    if arguments.dry_run {
        println!("{}",serde_json::to_string_pretty(resolved.plan())?);
    } else {
        let manifest=svg::execute(&resolved,std::path::Path::new(&arguments.output_directory),&ProcessCancellationToken::new())?;
        println!("{}",serde_json::to_string_pretty(&manifest)?);
    }
    Ok(())
}
