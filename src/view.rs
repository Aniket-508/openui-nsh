use crate::{
    HostEvent, Phase, RenderSession, ToolCall,
    catalog::Kind,
    data,
    mount::{Key, Row, items, string},
};
use nsh_base::{SelectItem, SelectValue, button, input, select, theme};
use nsh_core::prelude::*;
use openui::{Element as OuiElement, Value};
use std::collections::HashMap;

/// A handle owned by the current NSH component. Keep one per mounted response.
#[derive(Clone, Copy)]
pub struct Renderer {
    session: Stored<RenderSession>,
    changed: Signal<()>,
}

impl Renderer {
    /// Call inside an NSH component, not in a binding that runs on every update.
    pub fn new(session: RenderSession) -> Self {
        Self {
            session: stored(session),
            changed: signal_with((), SignalEquals::Never),
        }
    }

    /// Read from a binding or effect. The read subscribes to session changes.
    pub fn with<R>(self, read: impl FnOnce(&RenderSession) -> R) -> R {
        self.changed.get();
        self.session.with(|s| read(s))
    }

    /// Publish one batch of changes, without cloning the parser or the session.
    pub fn update<R>(self, change: impl FnOnce(&mut RenderSession) -> R) -> R {
        let result = self.session.with(change);
        self.changed.set(());
        result
    }

    /// Drain without publishing another change. Safe to call from an effect.
    pub fn drain_events(self) -> Vec<HostEvent> {
        self.changed.get();
        self.session.with(RenderSession::drain_events)
    }

    /// Take authorized tool requests for the host to resolve outside the view.
    pub fn drain_tools(self) -> Vec<ToolCall> {
        self.changed.get();
        self.session.with(RenderSession::drain_tools)
    }
}

/// Mount once. NSH reconciles each level by occurrence, so a late sibling or
/// a new value does not replace a focused native text field.
pub fn render(renderer: Renderer) -> AnyElement {
    let tree = Tree {
        renderer,
        fields: stored(HashMap::new()),
    };
    view()
        .min_w(px(0.))
        .child(each(
            move || renderer.with(|s| s.mount.root.iter().cloned().collect::<Vec<_>>()),
            |row: &Row| row.key,
            move |row, _| tree.draw(row, None),
        ))
        .child(when(
            move || {
                renderer.with(|s| {
                    s.mount.root.is_none()
                        && matches!(s.phase(), Phase::Finished | Phase::Cancelled)
                })
            },
            || text("Unable to display this response.").text_color(|| theme().destructive),
        ))
        .into_element()
}

#[derive(Clone, Copy)]
struct Tree {
    renderer: Renderer,
    fields: Stored<HashMap<Key, ElementRef>>,
}

type Item = ReadSignal<Row>;

fn prop(e: &OuiElement, name: &str) -> SharedString {
    match e.prop(name) {
        Some(Value::String(value)) => value.clone().into(),
        _ => SharedString::default(),
    }
}

fn label(item: Item, name: &'static str) -> SharedString {
    item.with(|row| prop(&row.e, name))
}

impl Tree {
    fn children(self, key: Key, control: Option<Item>) -> AnyElement {
        each(
            move || {
                self.renderer
                    .with(|s| s.mount.children.get(&key).cloned().unwrap_or_default())
            },
            |row: &Row| row.key,
            move |row, _| self.draw(row, control),
        )
    }

    fn draw(self, item: Item, control: Option<Item>) -> Option<AnyElement> {
        let (key, kind) = item.with_untracked(|row| (row.key, Kind::from_name(row.e.component())));
        let r = self.renderer;
        let id = key.id();
        Some(match kind? {
            Kind::Card | Kind::Stack => view()
                .test_id(&id)
                .min_w(px(0.))
                .style_with(move |style| {
                    item.with(|row| {
                        let e = &row.e;
                        let mut s = if string(e, "direction") == "row" {
                            style.flex_row()
                        } else {
                            style.flex_col()
                        };
                        if e.component() == "Card" && string(e, "variant") != "clear" {
                            s = s
                                .p_4()
                                .rounded_lg()
                                .border_1()
                                .border_color(theme().border)
                                .bg(theme().card);
                        }
                        if e.prop("wrap").and_then(Value::as_bool) == Some(true) {
                            s = s.flex_wrap();
                        }
                        s = match string(e, "align") {
                            "start" => s.items_start(),
                            "end" => s.items_end(),
                            "center" => s.items_center(),
                            _ => s.items_stretch(),
                        };
                        s = match string(e, "justify") {
                            "between" => s.justify_between(),
                            "end" => s.justify_end(),
                            "center" => s.justify_center(),
                            _ => s.justify_start(),
                        };
                        s.gap(px(match string(e, "gap") {
                            "none" => 0.,
                            "s" => 6.,
                            "l" => 20.,
                            _ => 12.,
                        }))
                    })
                })
                .child(self.children(key, None))
                .into_element(),
            Kind::TextContent => text(move || label(item, "text"))
                .test_id(&id)
                .min_w(px(0.))
                .text_color(|| theme().foreground)
                .style_with(move |s| {
                    item.with(|row| match string(&row.e, "size") {
                        "small" => s.text_sm(),
                        "small-heavy" => s.text_sm().font_weight(FontWeight::SEMIBOLD),
                        "large" => s.text_lg(),
                        "large-heavy" => s.text_2xl().font_weight(FontWeight::SEMIBOLD),
                        _ => s.text_base(),
                    })
                })
                .into_element(),
            Kind::Form => view()
                .test_id(&id)
                .gap_4()
                .label(move || label(item, "name"))
                .child(self.children(key, None))
                .into_element(),
            Kind::FormControl => view()
                .test_id(&id)
                .gap_1()
                .child(
                    text(move || label(item, "label"))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(|| theme().foreground),
                )
                .child(self.children(key, Some(item)))
                .child(when(
                    move || !label(item, "hint").is_empty(),
                    move || {
                        text(move || label(item, "hint"))
                            .text_sm()
                            .text_color(|| theme().muted_foreground)
                    },
                ))
                .into_element(),
            Kind::Input | Kind::Select => {
                self.field(key, item, control, kind == Some(Kind::Select))
            }
            Kind::Buttons => view()
                .test_id(&id)
                .gap_2()
                .style_with(move |s| {
                    item.with(|row| {
                        if string(&row.e, "direction") == "column" {
                            s.flex_col()
                        } else {
                            s.flex_row().flex_wrap()
                        }
                    })
                })
                .child(self.children(key, None))
                .into_element(),
            Kind::Button => {
                let secondary = move || item.with(|row| string(&row.e, "variant") == "secondary");
                button()
                    .test_id(&id)
                    .disabled(move || {
                        r.with(|s| {
                            s.phase() != Phase::Finished
                                || s.mount.buttons.get(&key).is_none_or(|b| b.action.is_none())
                        })
                    })
                    .on_press(move || self.submit(|s| s.press_at(key)))
                    .style_with(move |s| {
                        item.with(|row| match string(&row.e, "size") {
                            "small" => s.px_3().py_1(),
                            "large" => s.px_5().py_3(),
                            _ => s.px_4().py_2(),
                        })
                    })
                    .rounded_lg()
                    .items_center()
                    .justify_center()
                    .bg(move || {
                        if secondary() {
                            theme().secondary
                        } else {
                            theme().primary
                        }
                    })
                    .active(|s| s.opacity(0.7))
                    .disabled_style(|s| s.opacity(0.45))
                    .child(
                        text(move || label(item, "label"))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if secondary() {
                                    theme().secondary_foreground
                                } else {
                                    theme().primary_foreground
                                }
                            }),
                    )
                    .into_element()
            }
            Kind::Tabs => self.tabs(key, item),
            Kind::TabItem => view()
                .test_id(&id)
                .gap_3()
                .child(self.children(key, None))
                .into_element(),
            Kind::Table => dynamic(move || item.with(|row| data::table(&row.e))),
            Kind::BarChart => dynamic(move || item.with(|row| data::chart(&row.e))),
            Kind::SelectItem | Kind::Col | Kind::Series => return None,
        })
    }

    fn submit(self, action: impl FnOnce(&mut RenderSession) -> Option<Key>) {
        if let Some(key) = self.renderer.update(action)
            && let Some(field) = self.fields.with(|fields| fields.get(&key).copied())
        {
            field.focus();
        }
    }

    fn field(self, key: Key, item: Item, control: Option<Item>, choice: bool) -> AnyElement {
        let r = self.renderer;
        let target = element_ref();
        self.fields.with(|fields| fields.insert(key, target));
        cleanup(move || {
            self.fields.try_with(|fields| fields.remove(&key));
        });
        let name = move || control.map_or_else(|| label(item, "name"), |c| label(c, "label"));
        let value = move || {
            r.with(|s| {
                s.mount
                    .fields
                    .get(&key)
                    .map(|f| f.value.clone())
                    .unwrap_or_default()
            })
        };
        let error = move || r.with(|s| s.mount.fields.get(&key).and_then(|f| f.error.clone()));
        let border = move || {
            if error().is_some() {
                theme().destructive
            } else {
                theme().input
            }
        };
        let disabled = move || r.with(|s| !s.active());
        let edit = move |v: &str| {
            r.update(|s| s.edit_at(key, v));
        };
        let id = key.id();
        let widget = if choice {
            let title = move || {
                item.with(|row| {
                    r.with(|s| {
                        let selected = s.mount.fields.get(&key).map(|f| f.value.as_str());
                        items(&row.e, "items")
                            .find(|option| Some(string(option, "value")) == selected)
                            .map_or_else(
                                || prop(&row.e, "placeholder"),
                                |option| prop(option, "label"),
                            )
                    })
                })
            };
            select()
                .items(move || item.with(|row| items(&row.e, "items")
                    .filter(|e| e.component() == "SelectItem")
                    .map(|e| SelectItem::new(prop(e, "value"), prop(e, "label"))).collect::<Vec<_>>()))
                .value(move || SelectValue::Controlled(Some(value().into())))
                .disabled(disabled).accessibility_label(move || Some(name()))
                .on_change(move |v: &Option<SharedString>| { if let Some(v) = v { edit(v); } })
                .popup_class("bg-popover border border-border rounded-lg p-1")
                .item_class("px-3 py-2 rounded-md text-popover-foreground focus:bg-accent selected:font-semibold")
                .trigger(view().test_id(&id).element_ref(&target)
                    .flex_row().items_center().justify_between().gap_2().px_3()
                    .style_with(move |s| item.with(|row| match string(&row.e, "size") {
                        "small" => s.py_1(), "large" => s.py_3(), _ => s.py_2(),
                    }))
                    .rounded_lg().border_1().border_color(border).bg(|| theme().background)
                    .child(text(title).text_color(|| theme().foreground))
                    .child(text("⌄").text_color(|| theme().muted_foreground)))
                .into_element()
        } else {
            let email = move || item.with(|row| string(&row.e, "type") == "email");
            input()
                .test_id(&id)
                .element_ref(&target)
                .label(name)
                .value(value)
                .placeholder(move || label(item, "placeholder").to_string())
                .keyboard_type(move || {
                    if email() {
                        KeyboardType::Email
                    } else {
                        KeyboardType::Default
                    }
                })
                .auto_capitalize(move || {
                    if email() {
                        AutoCapitalize::None
                    } else {
                        AutoCapitalize::Sentences
                    }
                })
                .disabled(disabled)
                .on_change(edit)
                .on_submit(move |_: &str| self.submit(|s| s.submit_from(key)))
                .border_1()
                .border_color(border)
                .rounded_lg()
                .px_3()
                .py_2()
                .bg(|| theme().background)
                .text_color(|| theme().foreground)
                .placeholder_color(|| color(theme().muted_foreground))
                .into_element()
        };
        view()
            .gap_1()
            .child(widget)
            .child(when(
                move || error().is_some(),
                move || {
                    text(move || error().unwrap_or_default())
                        .text_sm()
                        .text_color(|| theme().destructive)
                },
            ))
            .into_element()
    }

    fn tabs(self, key: Key, item: Item) -> AnyElement {
        let r = self.renderer;
        let header = view()
            .role(AccessibilityRole::Tablist)
            .flex_row()
            .flex_wrap()
            .gap_1()
            .p_1()
            .rounded_lg()
            .bg(|| theme().muted)
            .child(dynamic(move || {
                item.with(|row| {
                    items(&row.e, "items")
                        .filter(|e| e.component() == "TabItem")
                        .map(|tab| {
                            let value = prop(tab, "value");
                            let v = value.clone();
                            let selected = move || {
                                r.with(|s| {
                                    s.mount
                                        .tabs
                                        .get(&key)
                                        .is_some_and(|current| current == v.as_ref())
                                })
                            };
                            button()
                                .role(AccessibilityRole::Tab)
                                .selected(selected.clone())
                                .disabled(move || r.with(|s| !s.active()))
                                .on_press(move || {
                                    r.update(|s| s.choose_tab(key, value.to_string()))
                                })
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .bg(move || {
                                    if selected() {
                                        theme().background
                                    } else {
                                        theme().muted
                                    }
                                })
                                .child(text(prop(tab, "trigger")).text_color(|| theme().foreground))
                        })
                        .collect::<Vec<_>>()
                })
            }));
        view()
            .test_id(&key.id())
            .gap_3()
            .child(header)
            .child(self.children(key, None))
            .into_element()
    }
}
