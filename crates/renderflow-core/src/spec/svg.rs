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
        "svg.build.loss: native SVG presentation/raster derivatives require the declared lossy/review policy");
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
pub(super) fn extend_schema(schema: &mut serde_json::Value) {
    schema["$defs"]["svgRasterSettings"] = serde_json::json!({
  "additionalProperties": false,
  "properties": {
    "background": {
      "pattern": "^(transparent|#[0-9A-Fa-f]{6})$",
      "type": "string"
    },
    "dpi": {
      "default": 96,
      "maximum": 600,
      "minimum": 36,
      "type": "integer"
    },
    "fit": {
      "default": "contain",
      "enum": [
        "contain",
        "cover",
        "stretch"
      ]
    },
    "height": {
      "maximum": 8192,
      "minimum": 1,
      "type": "integer"
    },
    "metadata": {
      "$comment": "Each nonempty metadata value is limited to 4096 UTF-8 bytes at runtime. JSON Schema maxLength is a permissive Unicode-codepoint upper bound; C0 and C1 control characters are rejected.",
      "additionalProperties": false,
      "properties": {
        "Author": {
          "maxLength": 4096,
          "minLength": 1,
          "not": {
            "pattern": "[\\u0000-\\u001F\\u007F-\\u009F]"
          },
          "type": "string"
        },
        "Copyright": {
          "maxLength": 4096,
          "minLength": 1,
          "not": {
            "pattern": "[\\u0000-\\u001F\\u007F-\\u009F]"
          },
          "type": "string"
        },
        "Description": {
          "maxLength": 4096,
          "minLength": 1,
          "not": {
            "pattern": "[\\u0000-\\u001F\\u007F-\\u009F]"
          },
          "type": "string"
        },
        "Title": {
          "maxLength": 4096,
          "minLength": 1,
          "not": {
            "pattern": "[\\u0000-\\u001F\\u007F-\\u009F]"
          },
          "type": "string"
        }
      },
      "type": "object"
    },
    "width": {
      "maximum": 8192,
      "minimum": 1,
      "type": "integer"
    }
  },
  "required": [
    "width",
    "height"
  ],
  "type": "object"
});
    schema["$defs"]["svgViewportDimension"] = serde_json::json!({
  "type": "object",
  "additionalProperties": false,
  "required": [
    "value",
    "unit"
  ],
  "properties": {
    "value": {
      "type": "number",
      "minimum": 0.000001,
      "maximum": 10000000
    },
    "unit": {
      "enum": [
        "user_units",
        "px"
      ]
    }
  }
});
    schema["$defs"]["svgViewportSettings"] = serde_json::json!({
  "type": "object",
  "additionalProperties": false,
  "required": [
    "width",
    "height"
  ],
  "properties": {
    "width": {
      "$ref": "#/$defs/svgViewportDimension"
    },
    "height": {
      "$ref": "#/$defs/svgViewportDimension"
    },
    "source_view_box": {
      "anyOf": [
        {
          "type": "null"
        },
        {
          "type": "array",
          "minItems": 4,
          "maxItems": 4,
          "prefixItems": [
            {
              "type": "number",
              "minimum": -10000000,
              "maximum": 10000000
            },
            {
              "type": "number",
              "minimum": -10000000,
              "maximum": 10000000
            },
            {
              "type": "number",
              "minimum": 0.000001,
              "maximum": 10000000
            },
            {
              "type": "number",
              "minimum": 0.000001,
              "maximum": 10000000
            }
          ],
          "items": false
        }
      ]
    },
    "aspect": {
      "enum": [
        "preserve",
        "meet",
        "slice",
        "stretch"
      ],
      "default": "preserve"
    }
  }
});
    schema["$defs"]["svgExecution"] = serde_json::json!({
  "additionalProperties": false,
  "properties": {
    "operation": {
      "oneOf": [
        {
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
        },
        {
          "type": "object",
          "additionalProperties": false,
          "required": [
            "kind",
            "settings"
          ],
          "properties": {
            "kind": {
              "const": "viewport"
            },
            "settings": {
              "$ref": "#/$defs/svgViewportSettings"
            }
          }
        }
      ]
    },
    "schema": {
      "const": "renderflow.svg-build/v1"
    }
  },
  "required": [
    "schema",
    "operation"
  ],
  "type": "object"
});
    schema["$defs"]["executionPolicy"]["properties"]["svg"] = serde_json::json!({
  "anyOf": [
    {
      "$ref": "#/$defs/svgExecution"
    },
    {
      "type": "null"
    }
  ]
});
    let condition = serde_json::json!({
  "if": {
    "properties": {
      "execution": {
        "properties": {
          "svg": {
            "type": "object"
          }
        },
        "required": [
          "svg"
        ]
      }
    },
    "required": [
      "execution"
    ]
  },
  "then": {
    "properties": {
      "execution": {
        "$comment": "Rust native SVG admission additionally rejects every non-default unsupported execution field and enforces pixel/storage and tool/transform gates; declarations do not establish platform qualification.",
        "properties": {
          "ai": {
            "const": "deny"
          },
          "briefing": {
            "type": "null"
          },
          "composition": {
            "type": "null"
          },
          "fixed_layout_epub": {
            "type": "null"
          },
          "hygiene_policy": {
            "type": "null"
          },
          "lyrics": {
            "type": "null"
          },
          "max_parallel": {
            "const": 1
          },
          "minimum_fidelity": {
            "type": "null"
          },
          "network": {
            "const": "deny"
          },
          "optimization": {
            "const": "balanced"
          },
          "presentation": {
            "type": "null"
          },
          "print_pdf_interior": {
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
          "speech": {
            "type": "null"
          },
          "subtitles": {
            "type": "null"
          },
          "timeout_policy": {
            "type": "null"
          }
        }
      },
      "hygiene": {
        "maxProperties": 0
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
      },
      "profiles": {
        "maxProperties": 0
      },
      "publication": {
        "type": "null"
      },
      "sources": {
        "items": {
          "properties": {
            "format": {
              "const": "svg"
            },
            "geometry": {
              "type": "null"
            },
            "immutable": {
              "const": true
            },
            "kind": {
              "const": "artifact"
            },
            "media_type": {
              "enum": [
                "image/svg+xml",
                null
              ]
            },
            "members": {
              "maxItems": 0
            },
            "uri": {
              "type": "null"
            }
          },
          "required": [
            "path",
            "format"
          ]
        },
        "maxItems": 1,
        "minItems": 1
      },
      "targets": {
        "properties": {
          "all_reachable": {
            "const": false
          },
          "exact": {
            "items": {
              "properties": {
                "capability": {
                  "type": "null"
                },
                "family": {
                  "type": "null"
                },
                "format": {
                  "enum": [
                    "png",
                    "svg"
                  ]
                },
                "id": {
                  "type": "null"
                },
                "options": {
                  "maxProperties": 0
                },
                "preset": {
                  "type": "null"
                },
                "provider": {
                  "type": "null"
                },
                "requirement": {
                  "const": "required"
                },
                "role": {
                  "type": "null"
                },
                "template": {
                  "type": "null"
                },
                "transform": {
                  "type": "null"
                },
                "variant": {
                  "type": "null"
                }
              },
              "required": [
                "format"
              ]
            },
            "maxItems": 1,
            "minItems": 1
          },
          "exclude": {
            "$ref": "#/$defs/compositionEmptySelectors"
          },
          "include": {
            "$ref": "#/$defs/compositionEmptySelectors"
          },
          "intermediates": {
            "const": "cache_only"
          },
          "profiles": {
            "maxItems": 0
          }
        }
      },
      "transforms": {
        "type": "null"
      },
      "variables": {
        "maxProperties": 0
      }
    },
    "allOf": [
      {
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
                  "required": [
                    "operation"
                  ],
                  "properties": {
                    "operation": {
                      "required": [
                        "kind"
                      ],
                      "properties": {
                        "kind": {
                          "const": "raster"
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        },
        "then": {
          "properties": {
            "targets": {
              "properties": {
                "exact": {
                  "items": {
                    "properties": {
                      "format": {
                        "const": "png"
                      }
                    }
                  }
                }
              }
            }
          }
        }
      },
      {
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
                  "required": [
                    "operation"
                  ],
                  "properties": {
                    "operation": {
                      "required": [
                        "kind"
                      ],
                      "properties": {
                        "kind": {
                          "const": "viewport"
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        },
        "then": {
          "properties": {
            "targets": {
              "properties": {
                "exact": {
                  "items": {
                    "properties": {
                      "format": {
                        "const": "svg"
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    ]
  }
});
    if let Some(conditions) = schema.get_mut("allOf").and_then(serde_json::Value::as_array_mut) {
        conditions.push(condition);
    } else {
        schema["allOf"] = serde_json::json!([condition]);
    }
}
