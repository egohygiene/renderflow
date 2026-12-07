//! Explicit native SVG policy; unsupported ordinary-build controls refuse.
use anyhow::{ensure, Context, Result};
use super::{CollisionPolicy, ExecutionPolicy, IntermediatePolicy, RejectedLossClass, SourceKind, SpecDiagnostic, SpecV2, TargetRequirement};
use crate::image::svg::{SvgBuildPolicy, SvgLimits, SVG_TOOL_ID, SVG_TRANSFORM_ID};

pub(super) fn validate(spec:&SpecV2,diagnostics:&mut Vec<SpecDiagnostic>) {
    if spec.execution.svg.is_none() { return; }
    if let Err(error)=admit(spec) {
        diagnostics.push(SpecDiagnostic::new("$.execution.svg","svg.build.unsupported",error.to_string()));
    }
}
pub(crate) fn admit(spec:&SpecV2)->Result<(SvgBuildPolicy,SvgLimits)> {
    let policy=spec.execution.svg.clone().context("svg.build.policy: explicit SVG policy required")?;
    policy.validate()?;
    ensure!(spec.sources.len()==1 && spec.sources[0].kind==SourceKind::Artifact,
        "svg.build.source: require exactly one local artifact source");
    let source=&spec.sources[0];
    ensure!(source.path.as_deref().is_some_and(|path|!path.trim().is_empty())
        && source.uri.is_none() && source.members.is_empty() && source.geometry.is_none()
        && source.role.is_none() && source.detect && source.immutable && source.format.as_deref()==Some("svg")
        && source.media_type.as_deref().is_none_or(|value|value=="image/svg+xml"),
        "svg.build.source: declare an immutable local SVG; no URI/collection/page geometry");
    if let Some(pin)=&source.sha256 {
        ensure!(pin.len()==64 && pin.bytes().all(|byte|byte.is_ascii_hexdigit()),
            "svg.build.source.sha256: require a full SHA-256 payload digest");
    }
    ensure!(spec.profiles.is_empty() && spec.hygiene.is_empty() && spec.publication.is_none()
        && spec.variables.is_empty() && spec.transforms.is_none(),
        "svg.build.controls: native SVG does not accept profiles, hygiene, publication, variables or custom transforms");
    ensure!(spec.targets.exact.len()==1 && spec.targets.profiles.is_empty()
        && !spec.targets.all_reachable && spec.targets.include.is_empty() && spec.targets.exclude.is_empty()
        && spec.targets.intermediates==IntermediatePolicy::CacheOnly,
        "svg.build.targets: require one explicit native output without selectors or intermediate retention");
    let target=&spec.targets.exact[0];
    ensure!(target.format.as_deref()==Some(policy.operation.output_format())
        && target.id.is_none() && target.role.is_none() && target.family.is_none()
        && target.capability.is_none() && target.transform.is_none() && target.provider.is_none()
        && target.variant.is_none() && target.preset.is_none() && target.template.is_none()
        && target.options.is_empty() && target.requirement==TargetRequirement::Required,
        "svg.build.target: only the operation's exact format and required requirement are supported; renderer settings belong in execution.svg");
    ensure!(spec.output.collision==CollisionPolicy::Error
        && spec.output.naming_template==super::default_naming_template(),
        "svg.build.output: use a fresh bundle and the default naming policy; native output is output.<format>");
    let execution=&spec.execution;
    for (gate,id) in [(&execution.tools,SVG_TOOL_ID),(&execution.transforms,SVG_TRANSFORM_ID)] {
        ensure!(!gate.deny.iter().any(|value|value==id)
            && (gate.allow.is_empty() || gate.allow.iter().any(|value|value==id)),
            "svg.build.policy: the explicit native tool/transform is denied");
    }
    ensure!(!execution.reject_loss_classes.contains(&RejectedLossClass::Lossy),
        "svg.build.loss: SVG rasterization is lossy");
    let mut unsupported=execution.clone();
    unsupported.svg=None;
    unsupported.budgets=Default::default();
    unsupported.tools=Default::default();
    unsupported.transforms=Default::default();
    unsupported.requirements=Default::default();
    unsupported.reject_loss_classes.clear();
    ensure!(unsupported==ExecutionPolicy::default(),
        "svg.build.execution: unsupported execution controls must retain defaults; native SVG honors tool/transform gates, requirements and output/storage/artifact/depth budgets only");
    ensure!(execution.budgets.max_artifacts.is_none_or(|value|value>=2)
        && execution.budgets.max_depth.is_none_or(|value|value>=1),
        "svg.build.budget: one operation requires two artifacts and depth one");
    let defaults=SvgLimits::default();
    let limits=SvgLimits{
        max_output_bytes:execution.budgets.max_output_bytes.unwrap_or(defaults.max_output_bytes),
        max_storage_bytes:execution.budgets.max_storage_bytes.unwrap_or(defaults.max_storage_bytes),
    };
    ensure!(limits.max_output_bytes>0 && limits.max_output_bytes<=defaults.max_output_bytes
        && limits.max_storage_bytes>0 && limits.max_storage_bytes<=defaults.max_storage_bytes,
        "svg.build.budget: output/storage bounds must be positive and within the native profile");
    Ok((policy,limits))
}

/// Extend the canonical schema generator from the same explicit native policy.
pub(super) fn extend_schema(schema:&mut serde_json::Value) {
    schema["$defs"]["svgRasterSettings"]=serde_json::json!({
  "type": "object",
  "additionalProperties": false,
  "required": [
    "width",
    "height"
  ],
  "properties": {
    "width": {
      "type": "integer",
      "minimum": 1,
      "maximum": 8192
    },
    "height": {
      "type": "integer",
      "minimum": 1,
      "maximum": 8192
    },
    "fit": {
      "enum": [
        "contain",
        "cover",
        "stretch"
      ],
      "default": "contain"
    },
    "background": {
      "type": "string",
      "pattern": "^(transparent|#[0-9A-Fa-f]{6})$"
    },
    "dpi": {
      "type": "integer",
      "minimum": 36,
      "maximum": 600,
      "default": 96
    },
    "metadata": {
      "type": "object",
      "additionalProperties": false,
      "properties": {
        "Title": {
          "type": "string",
          "minLength": 1,
          "maxLength": 4096,
          "pattern": "^[^\\u0000-\\u001F\\u007F]*$"
        },
        "Description": {
          "type": "string",
          "minLength": 1,
          "maxLength": 4096,
          "pattern": "^[^\\u0000-\\u001F\\u007F]*$"
        },
        "Author": {
          "type": "string",
          "minLength": 1,
          "maxLength": 4096,
          "pattern": "^[^\\u0000-\\u001F\\u007F]*$"
        },
        "Copyright": {
          "type": "string",
          "minLength": 1,
          "maxLength": 4096,
          "pattern": "^[^\\u0000-\\u001F\\u007F]*$"
        }
      }
    }
  }
});
    schema["$defs"]["svgExecution"]=serde_json::json!({
  "type": "object",
  "additionalProperties": false,
  "required": [
    "schema",
    "operation"
  ],
  "properties": {
    "schema": {
      "const": "renderflow.svg-build/v1"
    },
    "operation": {
      "type": "object",
      "additionalProperties": false,
      "required": [
        "kind",
        "settings"
      ],
      "properties": {
        "kind": {
          "const": "raster"
        },
        "settings": {
          "$ref": "#/$defs/svgRasterSettings"
        }
      }
    }
  }
});
    schema["$defs"]["executionPolicy"]["properties"]["svg"]=serde_json::json!({
  "anyOf": [
    {
      "$ref": "#/$defs/svgExecution"
    },
    {
      "type": "null"
    }
  ]
});
    schema["allOf"].as_array_mut().expect("canonical schema has allOf").push(serde_json::json!({
  "if": {
    "required": [
      "execution"
    ],
    "properties": {
      "execution": {
        "required": [
          "svg"
        ],
        "properties": {
          "svg": {
            "type": "object"
          }
        }
      }
    }
  },
  "then": {
    "properties": {
      "sources": {
        "minItems": 1,
        "maxItems": 1,
        "items": {
          "required": [
            "path",
            "format"
          ],
          "properties": {
            "kind": {
              "const": "artifact"
            },
            "format": {
              "const": "svg"
            },
            "uri": {
              "type": "null"
            },
            "members": {
              "maxItems": 0
            },
            "geometry": {
              "type": "null"
            },
            "immutable": {
              "const": true
            },
            "media_type": {
              "enum": [
                "image/svg+xml",
                null
              ]
            }
          }
        }
      },
      "targets": {
        "properties": {
          "exact": {
            "minItems": 1,
            "maxItems": 1,
            "items": {
              "required": [
                "format"
              ],
              "properties": {
                "format": {
                  "const": "png"
                },
                "requirement": {
                  "const": "required"
                },
                "options": {
                  "maxProperties": 0
                },
                "id": {
                  "type": "null"
                },
                "role": {
                  "type": "null"
                },
                "family": {
                  "type": "null"
                },
                "capability": {
                  "type": "null"
                },
                "transform": {
                  "type": "null"
                },
                "provider": {
                  "type": "null"
                },
                "variant": {
                  "type": "null"
                },
                "preset": {
                  "type": "null"
                },
                "template": {
                  "type": "null"
                }
              }
            }
          },
          "profiles": {
            "maxItems": 0
          },
          "all_reachable": {
            "const": false
          },
          "include": {
            "$ref": "#/$defs/compositionEmptySelectors"
          },
          "exclude": {
            "$ref": "#/$defs/compositionEmptySelectors"
          },
          "intermediates": {
            "const": "cache_only"
          }
        }
      },
      "execution": {
        "properties": {
          "composition": {
            "type": "null"
          },
          "presentation": {
            "type": "null"
          },
          "briefing": {
            "type": "null"
          },
          "lyrics": {
            "type": "null"
          },
          "speech": {
            "type": "null"
          },
          "subtitles": {
            "type": "null"
          },
          "screenplay": {
            "type": "null"
          },
          "screenplay_body": {
            "type": "null"
          },
          "screenplay_pdf": {
            "type": "null"
          },
          "screenplay_recovery": {
            "type": "null"
          },
          "print_pdf_interior": {
            "type": "null"
          },
          "fixed_layout_epub": {
            "type": "null"
          },
          "hygiene_policy": {
            "type": "null"
          },
          "publication_policy": {
            "type": "null"
          },
          "redaction_policy": {
            "type": "null"
          },
          "retry_policy": {
            "type": "null"
          },
          "timeout_policy": {
            "type": "null"
          },
          "minimum_fidelity": {
            "type": "null"
          },
          "max_parallel": {
            "const": 1
          },
          "optimization": {
            "const": "balanced"
          },
          "network": {
            "const": "deny"
          },
          "ai": {
            "const": "deny"
          }
        },
        "$comment": "Rust native SVG admission additionally rejects every non-default unsupported execution field and enforces pixel/storage and tool/transform gates; declarations do not establish platform qualification."
      },
      "profiles": {
        "maxProperties": 0
      },
      "variables": {
        "maxProperties": 0
      },
      "hygiene": {
        "maxProperties": 0
      },
      "publication": {
        "type": "null"
      },
      "transforms": {
        "type": "null"
      },
      "output": {
        "properties": {
          "collision": {
            "const": "error"
          },
          "naming_template": {
            "const": "{source.id}/{target.role}.{ext}"
          }
        }
      }
    }
  }
}));
}
