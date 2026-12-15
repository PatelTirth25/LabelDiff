use serde_json::{Map, Value, json};
use utoipa::OpenApi;

use crate::{
    catalog::CatalogOpenApi, contribution::ContributionOpenApi, evidence::EvidenceOpenApi,
    imports::ImportOpenApi, notifications::NotificationOpenApi, review::ReviewOpenApi,
    saved_specs::SavedSpecsOpenApi,
};

pub fn openapi() -> Value {
    let mut spec = ImportOpenApi::openapi();
    spec.merge(ReviewOpenApi::openapi());
    spec.merge(CatalogOpenApi::openapi());
    spec.merge(EvidenceOpenApi::openapi());
    spec.merge(ContributionOpenApi::openapi());
    spec.merge(SavedSpecsOpenApi::openapi());
    spec.merge(NotificationOpenApi::openapi());
    spec.merge(crate::spec_draft::SpecDraftOpenApi::openapi());
    spec.merge(crate::digest::DigestOpenApi::openapi());
    serde_json::to_value(spec).expect("OpenAPI serialization")
}

pub fn proposal_schema() -> Value {
    let spec = openapi();
    let components = spec["components"]["schemas"]
        .as_object()
        .expect("OpenAPI schemas");
    let mut definitions = Map::new();
    collect_schema("ProposalV1", components, &mut definitions);
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": "#/$defs/ProposalV1",
        "$defs": definitions,
    })
}

fn collect_schema(
    name: &str,
    components: &Map<String, Value>,
    definitions: &mut Map<String, Value>,
) {
    if definitions.contains_key(name) {
        return;
    }
    let mut schema = components[name].clone();
    let mut references = Vec::new();
    rewrite_refs(&mut schema, &mut references);
    definitions.insert(name.to_owned(), schema);
    for referenced in references {
        collect_schema(&referenced, components, definitions);
    }
}

fn rewrite_refs(schema: &mut Value, references: &mut Vec<String>) {
    match schema {
        Value::Object(fields) => {
            if let Some(Value::String(reference)) = fields.get_mut("$ref")
                && let Some(name) = reference.strip_prefix("#/components/schemas/")
            {
                references.push(name.to_owned());
                *reference = format!("#/$defs/{name}");
            }
            for value in fields.values_mut() {
                rewrite_refs(value, references);
            }
        }
        Value::Array(items) => {
            for item in items {
                rewrite_refs(item, references);
            }
        }
        _ => {}
    }
}
