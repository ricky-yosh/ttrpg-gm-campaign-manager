//! GM-only, typed catalog projection and preferences.
use crate::{
    client::{CatalogItem, ItemCatalog},
    item_editor::{Definition, FieldKind},
    workspace::{CatalogPosition, ViewPosition},
};
use serde_json::{Number, Value};
use std::cmp::Ordering;

pub(crate) fn prefs(position: &ViewPosition, fields: &[Definition]) -> CatalogPosition {
    position.catalog.clone().unwrap_or_else(|| CatalogPosition {
        column_ids: fields
            .iter()
            .take(2)
            .filter(|f| f.id.len() <= 256)
            .map(|f| f.id.clone())
            .collect(),
        sort_key: None,
        descending: false,
    })
}
pub(crate) fn value_label(value: Option<&Value>, def: &Definition) -> String {
    let Some(v) = value.filter(|v| !v.is_null()) else {
        return "—".into();
    };
    match def.kind {
        FieldKind::Text => v.as_str().map(str::to_owned),
        FieldKind::Number => v.as_number().map(Number::to_string),
        FieldKind::Checkbox => v.as_bool().map(|v| if v { "True" } else { "False" }.into()),
        FieldKind::Choice => v
            .as_str()
            .and_then(|id| def.options.iter().find(|o| o.id == id))
            .map(|o| o.label.clone()),
    }
    .unwrap_or_else(|| "Unavailable value".into())
}
fn number_cmp(a: &Number, b: &Number) -> Ordering {
    // Exact within serde_json integral representations, including large u64.
    let ints = |n: &Number| {
        n.as_i64()
            .map(i128::from)
            .or_else(|| n.as_u64().map(i128::from))
    };
    match (ints(a), ints(b)) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(a), None) => compare_int_float(a, b.as_f64().expect("finite JSON number")),
        (None, Some(b)) => compare_int_float(b, a.as_f64().expect("finite JSON number")).reverse(),
        (None, None) => a
            .as_f64()
            .unwrap()
            .partial_cmp(&b.as_f64().unwrap())
            .expect("finite JSON numbers"),
    }
}
fn compare_int_float(a: i128, b: f64) -> Ordering {
    if b >= i128::MAX as f64 {
        return Ordering::Less;
    }
    if b <= i128::MIN as f64 {
        return Ordering::Greater;
    }
    let trunc = b.trunc() as i128;
    a.cmp(&trunc).then_with(|| {
        if b.fract() > 0. {
            Ordering::Less
        } else if b.fract() < 0. {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    })
}
fn name_cmp(a: &CatalogItem, b: &CatalogItem) -> Ordering {
    a.name.to_lowercase().cmp(&b.name.to_lowercase())
}
fn compare_values(
    a: Option<&Value>,
    b: Option<&Value>,
    def: &Definition,
    descending: bool,
) -> Ordering {
    // Empty text sorts with empty cells like the legacy catalog, but stays
    // an explicitly set value in the editor/persisted record.
    let nonempty = |v: &&Value| !v.is_null() && v.as_str() != Some("");
    let a = a.filter(nonempty);
    let b = b.filter(nonempty);
    let (a, b) = match (a, b) {
        (None, None) => return Ordering::Equal,
        (None, Some(_)) => return Ordering::Greater,
        (Some(_), None) => return Ordering::Less,
        (Some(a), Some(b)) => (a, b),
    };
    let result = match def.kind {
        FieldKind::Text => a
            .as_str()
            .map(str::to_lowercase)
            .cmp(&b.as_str().map(str::to_lowercase)),
        FieldKind::Number => match (a.as_number(), b.as_number()) {
            (Some(a), Some(b)) => number_cmp(a, b),
            _ => Ordering::Equal,
        },
        FieldKind::Checkbox => a.as_bool().cmp(&b.as_bool()),
        FieldKind::Choice => {
            let index = |v: &Value| {
                v.as_str()
                    .and_then(|id| def.options.iter().position(|o| o.id == id))
            };
            index(a).cmp(&index(b))
        }
    };
    if descending { result.reverse() } else { result }
}
pub(crate) fn matching<'a>(
    catalog: &'a ItemCatalog,
    position: &ViewPosition,
) -> Vec<&'a CatalogItem> {
    let prefs = prefs(position, &catalog.item_fields);
    let def = prefs
        .sort_key
        .as_ref()
        .and_then(|key| catalog.item_fields.iter().find(|d| &d.id == key));
    let query = position.filter.trim().to_lowercase();
    let mut result = catalog
        .items
        .iter()
        .filter(|i| i.name.to_lowercase().contains(&query))
        .collect::<Vec<_>>();
    result.sort_by(|a, b| {
        let order = if let Some(def) = def {
            compare_values(
                a.values.get(&def.id),
                b.values.get(&def.id),
                def,
                prefs.descending,
            )
        } else {
            let order = name_cmp(a, b);
            if prefs.descending {
                order.reverse()
            } else {
                order
            }
        };
        order
            .then_with(|| name_cmp(a, b))
            .then_with(|| a.id.cmp(&b.id))
    });
    result
}
pub(crate) fn catalog_view(
    state: &crate::state::State,
    kit: &rune_kit::Kit,
    pane_id: crate::workspace::Id,
    tab: &crate::workspace::Tab,
    focused: bool,
) -> rune::El {
    use crate::{action_button, heading, input, muted, state::State, tint, workspace::RecordKind};
    use rune::{col, row, text};
    let mut directory = col()
        .w_full()
        .min_w(0.)
        .min_h(0.)
        .grow(1.)
        .padding(10.)
        .gap(8.)
        .child(heading("GM item catalog"));
    let Some(scope) = state.catalog_scope(pane_id, tab.id) else {
        return directory.child(muted("Catalog unavailable."));
    };
    if focused {
        let search_scope = scope.clone();
        directory = directory
            .child(input(
                &state.new_item_name,
                "new-item-name",
                "New item name",
                |s| &mut s.new_item_name,
            ))
            .child(action_button(
                kit,
                "create-item",
                "Create item",
                true,
                |s| {
                    let name = s.new_item_name.text.clone();
                    s.report(move |model| model.create_story(RecordKind::Item, name));
                },
            ))
            .child(
                col()
                    .gap(4.)
                    .child(input(
                        &state.catalog_filter,
                        "catalog-filter",
                        "Search name",
                        |s| &mut s.catalog_filter,
                    ))
                    .child(action_button(
                        kit,
                        "catalog-filter-apply",
                        "Search",
                        true,
                        move |s| {
                            let query = s.catalog_filter.text.clone();
                            let scope = search_scope.clone();
                            s.report(move |m| m.catalog_preferences(scope, Some(query), None))
                        },
                    )),
            );
    } else if !tab.position.filter.is_empty() {
        directory = directory.child(muted(format!("Search: {}", tab.position.filter)));
    }
    let Some(catalog) = state
        .item_catalog
        .as_ref()
        .filter(|c| c.revision == state.revision)
    else {
        return directory.child(muted("Accepted catalog unavailable."));
    };
    let prefs = prefs(&tab.position, &catalog.item_fields);
    let mut fields = Vec::new();
    for id in &prefs.column_ids {
        if let Some(def) = catalog.item_fields.iter().find(|d| &d.id == id) {
            fields.push(def);
        }
    }
    if focused {
        let mut buttons = row().gap(4.).scroll_x();
        for (index, field) in catalog
            .item_fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.id.len() <= 256)
        {
            let mut next = prefs.clone();
            let selected = next.column_ids.contains(&field.id);
            if selected {
                next.column_ids.retain(|id| id != &field.id);
            } else if next.column_ids.len() < 64 {
                next.column_ids.push(field.id.clone());
            } else {
                continue;
            }
            let scope = scope.clone();
            buttons = buttons.child(action_button(
                kit,
                &format!("catalog-column-{index}"),
                &format!("{} {}", if selected { "✓" } else { "+" }, field.label),
                selected,
                move |s| {
                    let next = next.clone();
                    let scope = scope.clone();
                    s.report(move |m| m.catalog_preferences(scope, None, Some(next)));
                },
            ));
        }
        directory = directory
            .child(muted("Visible property columns"))
            .child(buttons);
    }
    let rows = matching(catalog, &tab.position);
    if let Some(id) = tab.position.selected_record_id.as_ref()
        && !catalog.items.iter().any(|i| &i.id == id)
    {
        directory = directory.child(muted("Previously selected item is unavailable."));
    }
    let name_w = 180.;
    let field_w = 145.;
    let width = name_w + field_w * fields.len() as f32;
    let header_button = |key: String, label: String, sort_key: Option<String>, w: f32| {
        let scope = scope.clone();
        let mut next = prefs.clone();
        let is_current = next.sort_key == sort_key;
        next.descending = is_current && !next.descending;
        next.sort_key = sort_key;
        let label = if is_current {
            format!("{label} {}", if prefs.descending { "↓" } else { "↑" })
        } else {
            label
        };
        action_button(kit, &key, &label, is_current, move |s: &mut State| {
            let scope = scope.clone();
            let next = next.clone();
            s.report(move |m| m.catalog_preferences(scope, None, Some(next)));
        })
        .w(w)
        .min_w(w)
        .max_w(w)
        .h(34.)
    };
    let mut header = row().w(width).min_h(34.).gap(0.).child(
        header_button("catalog-sort-name".into(), "Name".into(), None, name_w)
            .fill(tint(if prefs.sort_key.is_none() {
                "#eef0f2"
            } else {
                "#25343c"
            }))
            .sticky_left(0.),
    );
    for (index, field) in fields.iter().enumerate() {
        header = header.child(header_button(
            format!("catalog-sort-{index}"),
            field.label.clone(),
            Some(field.id.clone()),
            field_w,
        ));
    }
    let mut table = col().w(width).gap(2.).child(header);
    for (index, item) in rows.into_iter().enumerate() {
        let scope = scope.clone();
        let id = item.id.clone();
        let selected = tab.position.selected_record_id.as_ref() == Some(&id);
        let mut line = row().w(width).min_h(34.).gap(0.).child(
            action_button(
                kit,
                &format!("directory-{pane_id}-item-{index}"),
                &item.name,
                selected,
                move |s| {
                    let scope = scope.clone();
                    let id = id.clone();
                    s.report(move |m| m.open_catalog_item(scope, id));
                },
            )
            .w(name_w)
            .min_w(name_w)
            .max_w(name_w)
            .h(34.)
            .fill(tint(if selected { "#eef0f2" } else { "#25343c" }))
            .sticky_left(0.),
        );
        for field in &fields {
            line = line.child(
                col()
                    .w(field_w)
                    .min_w(field_w)
                    .max_w(field_w)
                    .h(34.)
                    .padding(6.)
                    .child(
                        text(value_label(item.values.get(&field.id), field))
                            .nowrap()
                            .color(tint("#e8e3d8")),
                    ),
            );
        }
        table = table.child(line);
    }
    let key = format!(
        "catalog-table-{}-{}-{}-{}-{}-{}",
        scope.campaign_id,
        scope.layout_id,
        scope.tab_id,
        state.catalog_mount_epoch,
        tab.position.scroll_x.to_bits(),
        tab.position.scroll_y.to_bits()
    );
    let restore = key.clone();
    let x = tab.position.scroll_x as f32;
    let y = tab.position.scroll_y as f32;
    directory.child(
        col()
            .key(key)
            .w_full()
            .min_w(0.)
            .min_h(0.)
            .grow(1.)
            .scroll_xy()
            .on_mount(move |_: &mut State, tx| tx.scroll_to_instant(restore.clone(), x, y))
            .on_scroll_offset(state.catalog_scroll_observer(scope))
            .child(table),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn numbers_sort_exact_and_unset_last_both_ways() {
        let listing:ItemCatalog=serde_json::from_value(json!({"revision":3,"itemFields":[{"id":"value","label":"Value","kind":"number","options":[]}],"items":[
            {"id":"b","name":"B","values":{"value":9007199254740993u64}},
            {"id":"a","name":"A","values":{"value":9007199254740992u64}},
            {"id":"c","name":"C","values":{"value":0}},
            {"id":"d","name":"D","values":{}}
        ]})).unwrap();
        let mut p = ViewPosition {
            catalog: Some(CatalogPosition {
                column_ids: vec!["value".into()],
                sort_key: Some("value".into()),
                descending: false,
            }),
            ..Default::default()
        };
        assert_eq!(
            matching(&listing, &p)
                .iter()
                .map(|i| i.id.as_str())
                .collect::<Vec<_>>(),
            ["c", "a", "b", "d"]
        );
        p.catalog.as_mut().unwrap().descending = true;
        assert_eq!(
            matching(&listing, &p)
                .iter()
                .map(|i| i.id.as_str())
                .collect::<Vec<_>>(),
            ["b", "a", "c", "d"]
        );
        assert_eq!(value_label(Some(&json!(0)), &listing.item_fields[0]), "0");
        for pair in [("-0.0", "0"), ("0", "0.0"), ("-0.0", "0.0")] {
            let a: Number = serde_json::from_str(pair.0).unwrap();
            let b: Number = serde_json::from_str(pair.1).unwrap();
            assert_eq!(number_cmp(&a, &b), Ordering::Equal);
            assert_eq!(number_cmp(&b, &a), Ordering::Equal);
        }
        assert_eq!(
            compare_int_float(9007199254740993, 9007199254740992.),
            Ordering::Greater
        );
    }
    #[test]
    fn checkbox_false_is_value_and_unknown_prefs_preserved() {
        let listing:ItemCatalog=serde_json::from_value(json!({"revision":3,"itemFields":[{"id":"value","label":"Value","kind":"checkbox","options":[]}],"items":[
            {"id":"a","name":"ALPHA","values":{"value":false}},{"id":"b","name":"Beta","values":{"value":true}},{"id":"c","name":"Gamma","values":{}}
        ]})).unwrap();
        let p = ViewPosition {
            filter: "a".into(),
            catalog: Some(CatalogPosition {
                column_ids: vec!["missing".into(), "value".into()],
                sort_key: Some("value".into()),
                descending: false,
            }),
            ..Default::default()
        };
        assert_eq!(
            matching(&listing, &p)
                .iter()
                .map(|i| i.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(
            prefs(&p, &listing.item_fields).column_ids,
            ["missing", "value"]
        );
        assert_eq!(
            value_label(Some(&json!(false)), &listing.item_fields[0]),
            "False"
        );
    }
}
