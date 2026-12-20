//! NSH views of a mounted response.
//!
//! Native controls (fields, buttons, tabs, sections) are created once per
//! occurrence key and read their props through bindings, so a streamed update
//! never replaces a focused editor. Display-only components rebuild when their
//! row changes. Handlers capture keys, never borrowed program values.

use crate::{
    Library, Phase, RenderSession, Renderer,
    catalog::Kind,
    mount::{Key, Read, Row, binding, items, string},
};
use nsh_base::{
    DataTableAlign, DataTableCell, DataTableColumn, DataTableStyles, SelectItem, SelectValue,
    button, checkbox, data_table, input,
    plot::{
        AxisPlacement, BandScale, Curve, Scale, SliceClass, TickFormat, bar, grid, line, pie, plot,
        plot_axis,
    },
    radio, radio_group, select, switch,
    text_view::PartStyle,
    theme,
};
use nsh_core::{
    element::{RowAccessor, Rows, StyleRefinement},
    prelude::*,
};
use openui_lang::{Element as OuiElement, Value, js};
use std::{collections::HashMap, sync::Arc};

type Item = ReadSignal<Row>;

/// Mount a response once. NSH reconciles each level by occurrence key, so a
/// late sibling or a new value does not replace a focused native control.
pub fn render(renderer: Renderer) -> AnyElement {
    let tree = Tree {
        r: renderer,
        library: stored(renderer.peek(|s| s.views.clone())),
        fields: stored(HashMap::new()),
    };
    view()
        .w_full()
        .min_w(px(0.))
        .child(each(
            move || renderer.with(|s| s.root().into_iter().collect::<Vec<_>>()),
            |row: &Row| row.key,
            move |row, _| tree.draw(row, None),
        ))
        .child(when(
            move || {
                renderer.with(|s| {
                    s.root().is_none() && matches!(s.phase(), Phase::Finished | Phase::Cancelled)
                })
            },
            || text("Unable to display this response.").text_color(|| theme().destructive),
        ))
        .into_element()
}

#[derive(Clone, Copy)]
struct Tree {
    r: Renderer,
    library: Stored<Library>,
    /// Native editors by field, focused after an invalid submit.
    fields: Stored<HashMap<Key, ElementRef>>,
}

/// A string prop with its catalog default, as an owned display string.
fn shared(e: &OuiElement, name: &str) -> SharedString {
    SharedString::from(string(e, name).to_owned())
}

/// A string prop that was actually given.
fn given<'a>(e: &'a OuiElement, name: &str) -> Option<&'a str> {
    e.props.get(name).and_then(Value::as_str)
}

fn prop(item: Item, name: &'static str) -> SharedString {
    item.with(|row| shared(row.e(), name))
}

fn display(value: &Value) -> SharedString {
    match value {
        Value::Str(s) => SharedString::from(s.clone()),
        v => SharedString::from(js::to_string(v)),
    }
}

fn chart_color(i: usize) -> AdaptiveColor {
    let t = theme();
    [t.chart_1, t.chart_2, t.chart_3, t.chart_4, t.chart_5][i % 5]
}

fn white() -> AdaptiveColor {
    hsla(0., 0., 1., 1.).into()
}

/// Flex layout shared by Stack and Card.
fn layout(s: StyleRefinement, e: &OuiElement) -> StyleRefinement {
    let mut s = if string(e, "direction") == "row" {
        s.flex_row()
    } else {
        s.flex_col()
    };
    let wrap = e.props.get("wrap").and_then(Read::bool) == Some(true);
    if wrap {
        s = s.flex_wrap();
    }
    s = match string(e, "align") {
        "start" => s.items_start(),
        "center" => s.items_center(),
        "end" => s.items_end(),
        "baseline" => s.items_baseline(),
        _ => s.items_stretch(),
    };
    s = match string(e, "justify") {
        // Upstream keeps wrapped rows left-aligned instead of uneven gutters.
        "between" if wrap => s.justify_start(),
        "between" => s.justify_between(),
        "around" => s.justify_around(),
        "evenly" => s.justify_evenly(),
        "center" => s.justify_center(),
        "end" => s.justify_end(),
        _ => s.justify_start(),
    };
    s = s.gap(px(match string(e, "gap") {
        "none" => 0.,
        "xs" => 4.,
        "s" => 6.,
        "l" => 20.,
        "xl" => 28.,
        "2xl" => 40.,
        _ => 12.,
    }));
    if e.name == "Card" {
        surface(s, string(e, "variant"))
    } else {
        s
    }
}

/// The card, sunk and clear container variants.
fn surface(s: StyleRefinement, variant: &str) -> StyleRefinement {
    match variant {
        "card" => s
            .w_full()
            .p(px(20.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme().border)
            .bg(theme().card),
        "sunk" => s.w_full().p(px(16.)).rounded(px(12.)).bg(theme().muted),
        _ => s,
    }
}

fn framed(body: impl IntoElement, variant: &str) -> AnyElement {
    let variant = variant.to_owned();
    view()
        .w_full()
        .min_w(px(0.))
        .style_with(move |s| surface(s, &variant))
        .child(body)
        .into_element()
}

impl Tree {
    fn children(self, item: Item, slot: &'static str) -> AnyElement {
        self.children_with(item, slot, None)
    }

    /// The visible rows of `slot`, keyed by occurrence.
    fn children_with(self, item: Item, slot: &'static str, control: Option<Item>) -> AnyElement {
        let r = self.r;
        each(
            move || {
                item.with(|row| {
                    r.with(|s| {
                        row.children(slot)
                            .filter(|c| !s.mount.hidden.contains(&c.key))
                            .collect::<Vec<_>>()
                    })
                })
            },
            |row: &Row| row.key,
            move |row, _| self.draw(row, control),
        )
    }

    fn draw(self, item: Item, control: Option<Item>) -> AnyElement {
        let (key, kind) = item.with_untracked(|row| (row.key, Kind::from_name(&row.e().name)));
        let id = key.id();
        let r = self.r;
        let Some(kind) = kind else {
            let library = self.library;
            // Custom controls read value/disabled/error via ControlHandle; rebuild only when
            // non-value configuration (name, rules) changes so edits keep widget state and focus.
            if r.peek(|s| s.mount.fields.contains_key(&key)) {
                let config = computed(move || {
                    item.with(|row| {
                        let e = row.e();
                        (e.props.get("name").cloned(), e.props.get("rules").cloned())
                    })
                });
                let widget = view()
                    .test_id(&id)
                    .min_w(px(0.))
                    .child(dynamic(move || {
                        config.with(|_| {
                            item.with_untracked(|row| library.with(|l| l.draw(row.e(), row.key, r)))
                        })
                    }))
                    .into_element();
                return self.with_error(key, widget);
            }
            return view()
                .test_id(&id)
                .min_w(px(0.))
                .child(dynamic(move || {
                    item.with(|row| library.with(|l| l.draw(row.e(), row.key, r)))
                }))
                .into_element();
        };
        // Display-only components rebuild from their row.
        let shown = |draw: fn(&OuiElement) -> AnyElement| {
            view()
                .test_id(&id)
                .min_w(px(0.))
                .child(dynamic(move || item.with(|row| draw(row.e()))))
                .into_element()
        };
        match kind {
            Kind::Stack | Kind::Card => view()
                .test_id(&id)
                .min_w(px(0.))
                .style_with(move |s| item.with(|row| layout(s, row.e())))
                .child(self.children(item, "children"))
                .into_element(),
            Kind::Tabs => self.tabs(key, item),
            Kind::TabItem | Kind::AccordionItem => view()
                .test_id(&id)
                .w_full()
                .gap_3()
                .child(self.children(item, "content"))
                .into_element(),
            Kind::Accordion => self.accordion(key, item),
            Kind::Steps => view()
                .test_id(&id)
                .w_full()
                .gap_3()
                .child(each(
                    move || {
                        item.with(|row| {
                            r.with(|s| {
                                row.children("items")
                                    .filter(|c| !s.mount.hidden.contains(&c.key))
                                    .collect::<Vec<_>>()
                            })
                        })
                    },
                    |row: &Row| row.key,
                    move |row, index| step(row, Some(index)),
                ))
                .into_element(),
            Kind::StepsItem => step(item, None),
            Kind::Separator => shown(separator),
            Kind::CardHeader => shown(card_header),
            Kind::TextContent => text(move || prop(item, "text"))
                .test_id(&id)
                .min_w(px(0.))
                .text_color(|| theme().foreground)
                .style_with(move |s| {
                    item.with(|row| match string(row.e(), "size") {
                        "small" => s.text_sm(),
                        "small-heavy" => s.text_sm().font_weight(FontWeight::SEMIBOLD),
                        "large" => s.text_lg(),
                        "large-heavy" => s.text_2xl().font_weight(FontWeight::SEMIBOLD),
                        _ => s.text_base(),
                    })
                })
                .into_element(),
            Kind::MarkDownRenderer => {
                shown(|e| framed(markdown(string(e, "textMarkdown")), string(e, "variant")))
            }
            Kind::Callout => self.callout(key, item),
            Kind::Image => shown(image),
            Kind::CodeBlock => {
                shown(|e| code_block(string(e, "language"), string(e, "codeString")))
            }
            Kind::Table => view()
                .test_id(&id)
                .w_full()
                .min_w(px(0.))
                .child(dynamic(move || item.with(|row| self.table(row))))
                .into_element(),
            Kind::TagBlock => shown(|e| {
                let tags = e.props.get("tags").and_then(Read::list).unwrap_or_default();
                tags.iter()
                    .fold(
                        view().flex_row().flex_wrap().gap(px(6.)).w_full(),
                        |v, t| v.child(tag(display(t), "secondary")),
                    )
                    .into_element()
            }),
            Kind::Tag => shown(|e| tag(shared(e, "text"), string(e, "variant"))),
            Kind::ListBlock => view()
                .test_id(&id)
                .w_full()
                .child(each(
                    move || {
                        item.with(|row| {
                            r.with(|s| {
                                row.children("items")
                                    .filter(|c| !s.mount.hidden.contains(&c.key))
                                    .collect::<Vec<_>>()
                            })
                        })
                    },
                    |row: &Row| row.key,
                    move |row, index| {
                        let numbered = item.with_untracked(|p| string(p.e(), "variant") != "image");
                        self.list_item(row, Some((numbered, index)))
                    },
                ))
                .into_element(),
            Kind::ListItem => self.list_item(item, None),
            Kind::FollowUpBlock => view()
                .test_id(&id)
                .w_full()
                .child(self.children(item, "items"))
                .into_element(),
            Kind::FollowUpItem => self.follow_up(key, item),
            Kind::BarChart | Kind::HorizontalBarChart => {
                let horizontal = kind == Kind::HorizontalBarChart;
                view()
                    .test_id(&id)
                    .w_full()
                    .min_w(px(0.))
                    .child(dynamic(move || item.with(|row| bars(row, horizontal))))
                    .into_element()
            }
            Kind::LineChart => view()
                .test_id(&id)
                .w_full()
                .min_w(px(0.))
                .child(dynamic(move || item.with(lines)))
                .into_element(),
            Kind::PieChart => shown(pie_chart),
            Kind::Form => view()
                .test_id(&id)
                .w_full()
                .gap_4()
                .label(move || prop(item, "name"))
                .child(self.children(item, "fields"))
                .child(self.children(item, "children"))
                .child(self.children(item, "buttons"))
                .into_element(),
            Kind::FormControl => view()
                .test_id(&id)
                .w_full()
                .gap(px(6.))
                .child(
                    text(move || prop(item, "label"))
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(|| theme().foreground),
                )
                .child(self.children_with(item, "input", Some(item)))
                .child(when(
                    move || !prop(item, "hint").is_empty(),
                    move || {
                        text(move || prop(item, "hint"))
                            .text_sm()
                            .text_color(|| theme().muted_foreground)
                    },
                ))
                .into_element(),
            Kind::Input
            | Kind::TextArea
            | Kind::Select
            | Kind::RadioGroup
            | Kind::CheckBoxGroup
            | Kind::SwitchGroup => self.field(key, item, control, kind),
            Kind::Buttons => view()
                .test_id(&id)
                .w_full()
                .gap_2()
                .style_with(move |s| {
                    item.with(|row| {
                        if string(row.e(), "direction") == "column" {
                            s.flex_col()
                        } else {
                            s.flex_row().flex_wrap()
                        }
                    })
                })
                .child(self.children(item, "buttons"))
                .into_element(),
            Kind::Button => self.button(
                key,
                move || prop(item, "label"),
                move || item.with(|row| Look::of(row.e())),
                move || item.with(|row| Size::of(row.e())),
            ),
            // Data for their parents, never drawn on their own.
            Kind::SelectItem
            | Kind::CheckBoxItem
            | Kind::RadioItem
            | Kind::SwitchItem
            | Kind::Col
            | Kind::Series => view().into_element(),
        }
    }

    /// Run a pressable's action; focus the first invalid field if it refused.
    fn press(self, key: Key) {
        self.submit(|s| s.press_at(key));
    }

    fn submit(self, action: impl FnOnce(&mut RenderSession) -> Option<Key>) {
        if let Some(key) = self.r.update(action)
            && let Some(field) = self.fields.with(|fields| fields.get(&key).copied())
        {
            field.focus();
        }
    }

    fn button(
        self,
        key: Key,
        label: impl Fn() -> SharedString + 'static,
        look: impl Fn() -> Look + Copy + 'static,
        size: impl Fn() -> Size + Copy + 'static,
    ) -> AnyElement {
        let r = self.r;
        button()
            .test_id(&key.id())
            .disabled(move || {
                r.with(|s| s.phase() != Phase::Finished || !s.mount.buttons.contains_key(&key))
            })
            .on_press(move || self.press(key))
            .flex_row()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .style_with(move |s| {
                let s = match size() {
                    Size::ExtraSmall => s.px_2().py(px(2.)),
                    Size::Small => s.px_3().py_1(),
                    Size::Medium => s.px_4().py_2(),
                    Size::Large => s.px_5().py_3(),
                };
                match look() {
                    Look::Primary => s.bg(theme().primary),
                    Look::Secondary => s
                        .bg(theme().background)
                        .border_1()
                        .border_color(theme().border),
                    Look::Tertiary => s,
                    Look::Destructive => s.bg(theme().destructive),
                }
            })
            .active(|s| s.opacity(0.7))
            .disabled_style(|s| s.opacity(0.45))
            .child(
                text(label)
                    .font_weight(FontWeight::MEDIUM)
                    .style_with(move |s| match size() {
                        Size::ExtraSmall => s.text_xs(),
                        Size::Small => s.text_sm(),
                        _ => s,
                    })
                    .text_color(move || match look() {
                        Look::Primary => theme().primary_foreground,
                        Look::Destructive => white(),
                        _ => theme().foreground,
                    }),
            )
            .into_element()
    }

    fn field(self, key: Key, item: Item, control: Option<Item>, kind: Kind) -> AnyElement {
        let name = move || control.map_or_else(|| prop(item, "name"), |c| prop(c, "label"));
        let widget = match kind {
            Kind::Select => self.select(key, item, name),
            Kind::RadioGroup => self.radios(key, item, name),
            Kind::CheckBoxGroup | Kind::SwitchGroup => {
                self.toggles(key, item, name, kind == Kind::SwitchGroup)
            }
            _ => self.editor(key, item, name, kind == Kind::TextArea),
        };
        self.with_error(key, widget)
    }

    fn with_error(self, key: Key, widget: AnyElement) -> AnyElement {
        let r = self.r;
        let error = move || r.with(|s| s.mount.fields.get(&key).and_then(|f| f.error.clone()));
        view()
            .w_full()
            .gap(px(6.))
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

    /// Register a native editor for focus after an invalid submit.
    fn focusable(self, key: Key) -> ElementRef {
        let target = element_ref();
        self.fields.with(|fields| fields.insert(key, target));
        cleanup(move || {
            self.fields.try_with(|fields| fields.remove(&key));
        });
        target
    }

    fn editor(
        self,
        key: Key,
        item: Item,
        name: impl Fn() -> SharedString + Copy + 'static,
        multiline: bool,
    ) -> AnyElement {
        let r = self.r;
        let target = self.focusable(key);
        let value = move || {
            r.with(|s| {
                s.mount
                    .fields
                    .get(&key)
                    .map(|f| f.text().to_owned())
                    .unwrap_or_default()
            })
        };
        let invalid =
            move || r.with(|s| s.mount.fields.get(&key).is_some_and(|f| f.error.is_some()));
        let kind = move || item.with(|row| string(row.e(), "type").to_owned());
        let rows = move || {
            item.with(|row| {
                row.e()
                    .props
                    .get("rows")
                    .and_then(Read::num)
                    .map_or(3., |n| n.clamp(1., 24.)) as f32
            })
        };
        let field = input()
            .test_id(&key.id())
            .element_ref(&target)
            .label(name)
            .value(value)
            .placeholder(move || item.with(|row| string(row.e(), "placeholder").to_owned()))
            .multiline(multiline)
            .masked(move || !multiline && kind() == "password")
            .keyboard_type(move || match kind().as_str() {
                "email" => KeyboardType::Email,
                "url" => KeyboardType::Url,
                "number" => KeyboardType::Decimal,
                _ => KeyboardType::Default,
            })
            .auto_capitalize(move || match kind().as_str() {
                "text" if !multiline => AutoCapitalize::Sentences,
                _ if multiline => AutoCapitalize::Sentences,
                _ => AutoCapitalize::None,
            })
            .disabled(move || r.with(|s| !s.active()))
            .on_change(move |v: &str| {
                r.update(|s| s.edit_at(key, v));
            })
            .w_full()
            .border_1()
            .border_color(move || {
                if invalid() {
                    theme().destructive
                } else {
                    theme().input
                }
            })
            .rounded(px(8.))
            .px_3()
            .py_2()
            .bg(|| theme().background)
            .text_color(|| theme().foreground)
            .placeholder_color(|| color(theme().muted_foreground));
        if multiline {
            field
                .style_with(move |s| s.min_h(px(rows() * 22. + 16.)))
                .into_element()
        } else {
            field
                .on_submit(move |_: &str| self.submit(|s| s.submit_from(key)))
                .into_element()
        }
    }

    fn select(
        self,
        key: Key,
        item: Item,
        name: impl Fn() -> SharedString + Copy + 'static,
    ) -> AnyElement {
        let r = self.r;
        let target = self.focusable(key);
        let value = move || {
            r.with(|s| {
                s.mount
                    .fields
                    .get(&key)
                    .map(|f| f.text().to_owned())
                    .unwrap_or_default()
            })
        };
        let invalid =
            move || r.with(|s| s.mount.fields.get(&key).is_some_and(|f| f.error.is_some()));
        let title = move || {
            let selected = value();
            item.with(|row| {
                items(row.e(), "items")
                    .find(|o| o.name == "SelectItem" && string(o, "value") == selected)
                    .map_or_else(|| shared(row.e(), "placeholder"), |o| shared(o, "label"))
            })
        };
        let selected = move || !value().is_empty();
        select()
            .items(move || {
                item.with(|row| {
                    items(row.e(), "items")
                        .filter(|o| o.name == "SelectItem")
                        .map(|o| SelectItem::new(shared(o, "value"), shared(o, "label")))
                        .collect::<Vec<_>>()
                })
            })
            .value(move || {
                let v = value();
                SelectValue::Controlled((!v.is_empty()).then(|| v.into()))
            })
            .disabled(move || r.with(|s| !s.active()))
            .accessibility_label(move || Some(name()))
            .on_change(move |v: &Option<SharedString>| {
                if let Some(v) = v {
                    r.update(|s| s.edit_at(key, v));
                }
            })
            .popup_class("bg-popover border border-border rounded-lg p-1")
            .item_class(
                "px-3 py-2 rounded-md text-popover-foreground focus:bg-accent selected:font-semibold",
            )
            .trigger(
                view()
                    .test_id(&key.id())
                    .element_ref(&target)
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .style_with(move |s| {
                        item.with(|row| match string(row.e(), "size") {
                            "small" => s.py_1(),
                            "large" => s.py_3(),
                            _ => s.py_2(),
                        })
                    })
                    .rounded(px(8.))
                    .border_1()
                    .border_color(move || {
                        if invalid() {
                            theme().destructive
                        } else {
                            theme().input
                        }
                    })
                    .bg(|| theme().background)
                    .child(text(title).text_color(move || {
                        if selected() {
                            theme().foreground
                        } else {
                            theme().muted_foreground
                        }
                    }))
                    .child(text("⌄").text_color(|| theme().muted_foreground)),
            )
            .into_element()
    }

    fn radios(
        self,
        key: Key,
        item: Item,
        name: impl Fn() -> SharedString + Copy + 'static,
    ) -> AnyElement {
        let r = self.r;
        radio_group()
            .accessibility_label(move || Some(name()))
            .test_id(&key.id())
            .w_full()
            .gap_2()
            .child(dynamic(move || {
                item.with(|row| {
                    items(row.e(), "items")
                        .filter(|i| i.name == "RadioItem")
                        .map(|i| {
                            let value = string(i, "value").to_owned();
                            let current = value.clone();
                            let checked = move || {
                                r.with(|s| {
                                    s.mount
                                        .fields
                                        .get(&key)
                                        .is_some_and(|f| f.text() == current)
                                })
                            };
                            let dot = checked.clone();
                            radio()
                                .checked(checked)
                                .disabled(move || r.with(|s| !s.active()))
                                .on_change(move |_: &bool| {
                                    r.update(|s| s.edit_at(key, &value));
                                })
                                .flex_row()
                                .items_start()
                                .gap_2()
                                .child(
                                    view()
                                        .w(px(16.))
                                        .h(px(16.))
                                        .mt(px(2.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .border_1()
                                        .border_color(|| theme().primary)
                                        .items_center()
                                        .justify_center()
                                        .child(when(dot, || {
                                            view()
                                                .w(px(8.))
                                                .h(px(8.))
                                                .rounded_full()
                                                .bg(|| theme().primary)
                                        })),
                                )
                                .child(choice_copy(shared(i, "label"), given(i, "description")))
                        })
                        .collect::<Vec<_>>()
                })
            }))
            .into_element()
    }

    fn toggles(
        self,
        key: Key,
        item: Item,
        name: impl Fn() -> SharedString + Copy + 'static,
        switches: bool,
    ) -> AnyElement {
        let r = self.r;
        let entry = if switches {
            "SwitchItem"
        } else {
            "CheckBoxItem"
        };
        let group = view()
            .test_id(&key.id())
            .label(name)
            .w_full()
            .gap_2()
            .child(dynamic(move || {
                item.with(|row| {
                    items(row.e(), "items")
                        .filter(|i| i.name == entry)
                        .map(|i| {
                            let item_name = string(i, "name").to_owned();
                            let title = given(i, "label").map_or_else(
                                || SharedString::from(item_name.clone()),
                                |l| SharedString::from(l.to_owned()),
                            );
                            let copy = choice_copy(title, given(i, "description"));
                            let probe = item_name.clone();
                            let on = move || {
                                r.with(|s| {
                                    s.mount.fields.get(&key).is_some_and(|f| f.checked(&probe))
                                })
                            };
                            let toggle = move |checked: &bool| {
                                r.update(|s| s.check_at(key, &item_name, *checked));
                            };
                            let disabled = move || r.with(|s| !s.active());
                            if switches {
                                switch()
                                    .checked(on)
                                    .disabled(disabled)
                                    .on_change(toggle)
                                    .flex_row()
                                    .items_start()
                                    .gap_3()
                                    .track_class(
                                        "w-9 h-5 mt-0.5 shrink-0 rounded-full bg-input checked:bg-primary p-0.5",
                                    )
                                    .thumb_class(
                                        "w-4 h-4 rounded-full bg-background checked:translate-x-4 transition-transform",
                                    )
                                    .child(copy)
                                    .into_element()
                            } else {
                                checkbox()
                                    .checked(on)
                                    .disabled(disabled)
                                    .on_change(toggle)
                                    .flex_row()
                                    .items_start()
                                    .gap_2()
                                    .indicator_class(
                                        "w-4 h-4 mt-0.5 shrink-0 rounded border border-primary checked:bg-primary",
                                    )
                                    .child(copy)
                                    .into_element()
                            }
                        })
                        .collect::<Vec<_>>()
                })
            }));
        if switches {
            view()
                .w_full()
                .style_with(move |s| item.with(|row| surface(s, string(row.e(), "variant"))))
                .child(group)
                .into_element()
        } else {
            group.into_element()
        }
    }

    fn tabs(self, key: Key, item: Item) -> AnyElement {
        let r = self.r;
        let header = view()
            .role(AccessibilityRole::Tablist)
            .flex_row()
            .flex_wrap()
            .self_start()
            .gap_1()
            .p_1()
            .rounded(px(8.))
            .bg(|| theme().muted)
            .child(dynamic(move || {
                item.with(|row| {
                    items(row.e(), "items")
                        .filter(|e| e.name == "TabItem")
                        .map(|tab| {
                            let value = string(tab, "value").to_owned();
                            let current = value.clone();
                            let selected =
                                move || r.with(|s| s.mount.choices.get(&key) == Some(&current));
                            button()
                                .role(AccessibilityRole::Tab)
                                .selected(selected.clone())
                                .disabled(move || r.with(|s| !s.active()))
                                .on_press(move || r.update(|s| s.choose(key, value.clone())))
                                .px_3()
                                .py_1()
                                .rounded(px(6.))
                                .bg(move || {
                                    if selected() {
                                        theme().background
                                    } else {
                                        theme().muted
                                    }
                                })
                                .child(
                                    text(shared(tab, "trigger"))
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(|| theme().foreground),
                                )
                        })
                        .collect::<Vec<_>>()
                })
            }));
        // Only the selected tab is mounted.
        let panel = each(
            move || {
                item.with(|row| {
                    r.with(|s| {
                        let choice = s.mount.choices.get(&key).map(String::as_str);
                        row.children("items")
                            .filter(|c| {
                                !s.mount.hidden.contains(&c.key)
                                    && Some(string(c.e(), "value")) == choice
                            })
                            .collect::<Vec<_>>()
                    })
                })
            },
            |row: &Row| row.key,
            move |row, _| self.draw(row, None),
        );
        view()
            .test_id(&key.id())
            .w_full()
            .gap_3()
            .child(header)
            .child(panel)
            .into_element()
    }

    fn accordion(self, key: Key, item: Item) -> AnyElement {
        let r = self.r;
        view()
            .test_id(&key.id())
            .w_full()
            .child(each(
                move || {
                    item.with(|row| {
                        r.with(|s| {
                            row.children("items")
                                .filter(|c| {
                                    !s.mount.hidden.contains(&c.key)
                                        && c.e().name == "AccordionItem"
                                })
                                .collect::<Vec<_>>()
                        })
                    })
                },
                |row: &Row| row.key,
                move |section, _| self.section(key, section),
            ))
            .into_element()
    }

    /// One accordion section. The open one mounts its content; "" closes all.
    fn section(self, parent: Key, item: Item) -> AnyElement {
        let r = self.r;
        let open = move || {
            r.with(|s| {
                item.with(|row| {
                    let value = string(row.e(), "value");
                    !value.is_empty() && s.mount.choices.get(&parent).is_some_and(|c| c == value)
                })
            })
        };
        let header = button()
            .test_id(&item.with_untracked(|row| row.key.id()))
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .py_4()
            .disabled(move || r.with(|s| !s.active()))
            .expanded(move || Some(open()))
            .on_press(move || {
                let value = item.with_untracked(|row| string(row.e(), "value").to_owned());
                r.update(|s| {
                    let next = if s.mount.choices.get(&parent) == Some(&value) {
                        String::new()
                    } else {
                        value
                    };
                    s.choose(parent, next);
                });
            })
            .child(
                text(move || prop(item, "trigger"))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(|| theme().foreground),
            )
            .child(
                text(move || if open() { "⌃" } else { "⌄" })
                    .text_color(|| theme().muted_foreground),
            );
        view()
            .w_full()
            .border_b(px(1.))
            .border_color(|| theme().border)
            .child(header)
            .child(when(open, move || {
                view().w_full().pb_4().child(self.draw(item, None))
            }))
            .into_element()
    }

    fn callout(self, key: Key, item: Item) -> AnyElement {
        let r = self.r;
        view()
            .test_id(&key.id())
            .w_full()
            .min_w(px(0.))
            .child(dynamic(move || {
                item.with(|row| {
                    r.with(|s| {
                        let e = row.e();
                        let bound = binding(e, "visible").map(str::to_owned);
                        let shown = match &bound {
                            Some(name) => s.state(name),
                            None => e.props.get("visible"),
                        }
                        .and_then(Read::bool);
                        if !shown.unwrap_or(bound.is_none()) {
                            return None;
                        }
                        Some(callout(e, bound.filter(|_| s.active()), r))
                    })
                })
            }))
            .into_element()
    }

    fn list_item(self, item: Item, lead: Option<(bool, ReadSignal<usize>)>) -> AnyElement {
        let r = self.r;
        let key = item.with_untracked(|row| row.key);
        let lead = move || {
            lead.map(|(numbered, index)| {
                if numbered {
                    marker(move || SharedString::from((index.get() + 1).to_string()))
                } else {
                    thumbnail(item)
                }
            })
        };
        view()
            .test_id(&key.id())
            .w_full()
            .child(dynamic(move || {
                item.with(|row| {
                    let e = row.e();
                    // The mount is rebuilt before rows update, so it matches `row`.
                    let pressable = r.peek(|s| s.mount.buttons.contains_key(&key));
                    let body = view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .py_2()
                        .when_some(lead(), |v, lead| v.child(lead))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(2.))
                                .child(
                                    text(shared(e, "title"))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(|| theme().foreground),
                                )
                                .when_some(given(e, "subtitle").map(str::to_owned), |v, sub| {
                                    v.child(
                                        text(sub).text_sm().text_color(|| theme().muted_foreground),
                                    )
                                }),
                        )
                        .when(pressable, |v| {
                            let trailing = given(e, "actionLabel")
                                .map_or_else(|| "›".to_owned(), |l| format!("{l} ›"));
                            v.child(
                                text(trailing)
                                    .text_sm()
                                    .text_color(|| theme().muted_foreground),
                            )
                        });
                    if pressable {
                        button()
                            .w_full()
                            .disabled(move || r.with(|s| s.phase() != Phase::Finished))
                            .on_press(move || self.press(key))
                            .disabled_style(|s| s.opacity(0.45))
                            .child(body)
                            .into_element()
                    } else {
                        body.into_element()
                    }
                })
            }))
            .into_element()
    }

    fn follow_up(self, key: Key, item: Item) -> AnyElement {
        let r = self.r;
        button()
            .test_id(&key.id())
            .w_full()
            .flex_row()
            .items_center()
            .gap_3()
            .py_2()
            .border_b(px(1.))
            .border_color(|| theme().border)
            .disabled(move || r.with(|s| s.phase() != Phase::Finished))
            .on_press(move || self.press(key))
            .disabled_style(|s| s.opacity(0.45))
            .child(text("↳").text_color(|| theme().muted_foreground))
            .child(
                text(move || prop(item, "text"))
                    .flex_1()
                    .min_w(px(0.))
                    .text_color(|| theme().foreground),
            )
            .child(text("›").text_color(|| theme().muted_foreground))
            .into_element()
    }

    fn table(self, row: &Row) -> AnyElement {
        const HEADER: f32 = 40.;
        const ROW: f32 = 40.;
        let mut columns = Vec::new();
        let mut data: Vec<(Vec<Cell>, bool)> = Vec::new();
        let mut count = 0;
        for col in row.children("columns").filter(|c| c.e().name == "Col") {
            let e = col.e();
            let numeric = string(e, "type") == "number";
            let values = match e.props.get("data") {
                Some(Value::List(values)) => values.as_slice(),
                Some(v @ Value::Element(_)) => std::slice::from_ref(v),
                _ => &[],
            };
            let mut parts = col.children("data");
            let cells: Vec<Cell> = values
                .iter()
                .map(|v| match v {
                    Value::Element(_) => parts
                        .next()
                        .filter(|p| !self.r.peek(|s| s.mount.hidden.contains(&p.key)))
                        .map_or(Cell::Text(SharedString::default()), |p| Cell::of(&p)),
                    v => Cell::Text(display(v)),
                })
                .collect();
            count = count.max(cells.len());
            let mut column = DataTableColumn::default();
            column.key = columns.len().to_string().into();
            column.title = Some(shared(e, "label"));
            column.width = Some(px(88.));
            column.min_width = column.width;
            column.grow = Some(1.);
            if numeric {
                column.align = DataTableAlign::End;
            }
            columns.push(column);
            data.push((cells, numeric));
        }
        if columns.is_empty() {
            return view().into_element();
        }
        let mut styles = DataTableStyles::default();
        styles.header_cell = Some(PartStyle(
            StyleRefinement::default()
                .px(px(8.))
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(|| theme().muted_foreground)
                .into(),
        ));
        styles.row = Some(PartStyle(
            StyleRefinement::default()
                .border_t(px(1.))
                .border_color(|| theme().border)
                .into(),
        ));
        data_table()
            .columns(columns)
            .row_count(count as u32)
            .row_height(px(ROW))
            .header_height(px(HEADER))
            .row_selectable(false)
            .column_selectable(false)
            .movable_columns(false)
            .resizable_columns(false)
            .styles(styles)
            .text_color(|| theme().foreground)
            .w_full()
            .h(px(HEADER + 2. + ROW * count.min(8) as f32))
            .flex_shrink_0()
            // DataTable recycles cells. Build only the visible part of ragged columns.
            .render_cell(move |cell: &DataTableCell| {
                let (cells, numeric) = &data[cell.column as usize];
                let content = match cells.get(cell.row as usize) {
                    Some(Cell::Text(t)) => text(t.clone())
                        .number_of_lines(1)
                        .w_full()
                        .when(*numeric, |t| t.text_right())
                        .into_element(),
                    Some(Cell::Tag(t, variant)) => tag(t.clone(), variant),
                    Some(Cell::Button {
                        key,
                        label,
                        look,
                        size,
                    }) => {
                        let (label, look, size) = (label.clone(), *look, *size);
                        self.button(*key, move || label.clone(), move || look, move || size)
                    }
                    None => view().into_element(),
                };
                view()
                    .w_full()
                    .h_full()
                    .px(px(8.))
                    .flex_row()
                    .items_center()
                    .when(*numeric, |v| v.justify_end())
                    .child(content)
            })
            .into_element()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Primary,
    Secondary,
    Tertiary,
    Destructive,
}
impl Look {
    fn of(e: &OuiElement) -> Self {
        match (string(e, "type"), string(e, "variant")) {
            ("destructive", _) => Self::Destructive,
            (_, "secondary") => Self::Secondary,
            (_, "tertiary") => Self::Tertiary,
            _ => Self::Primary,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    ExtraSmall,
    Small,
    Medium,
    Large,
}
impl Size {
    fn of(e: &OuiElement) -> Self {
        match string(e, "size") {
            "extra-small" => Self::ExtraSmall,
            "small" => Self::Small,
            "large" => Self::Large,
            _ => Self::Medium,
        }
    }
}

/// An owned table cell, drawn by the table's recycling cell closure.
enum Cell {
    Text(SharedString),
    Tag(SharedString, &'static str),
    Button {
        key: Key,
        label: SharedString,
        look: Look,
        size: Size,
    },
}
impl Cell {
    fn of(row: &Row) -> Self {
        let e = row.e();
        match e.name.as_str() {
            "Tag" => Self::Tag(
                shared(e, "text"),
                match string(e, "variant") {
                    "danger" => "danger",
                    "info" => "info",
                    "success" => "success",
                    "warning" => "warning",
                    _ => "neutral",
                },
            ),
            "Button" => Self::Button {
                key: row.key,
                label: shared(e, "label"),
                look: Look::of(e),
                size: Size::of(e),
            },
            _ => Self::Text(
                ["text", "label", "title"]
                    .into_iter()
                    .find_map(|p| given(e, p))
                    .map(|t| SharedString::from(t.to_owned()))
                    .unwrap_or_default(),
            ),
        }
    }
}

fn thumbnail(item: Item) -> AnyElement {
    view()
        .w(px(40.))
        .h(px(40.))
        .flex_shrink_0()
        .rounded(px(6.))
        .bg(|| theme().muted)
        .label(move || {
            item.with(|row| {
                row.e()
                    .props
                    .get("image")
                    .and_then(Read::map)
                    .and_then(|i| i.get("alt"))
                    .map(display)
                    .unwrap_or_default()
            })
        })
        .into_element()
}

fn marker(label: impl Fn() -> SharedString + 'static) -> AnyElement {
    view()
        .w(px(24.))
        .h(px(24.))
        .flex_shrink_0()
        .rounded_full()
        .bg(|| theme().muted)
        .items_center()
        .justify_center()
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(|| theme().foreground),
        )
        .into_element()
}

fn step(item: Item, index: Option<ReadSignal<usize>>) -> AnyElement {
    view()
        .test_id(&item.with_untracked(|row| row.key.id()))
        .w_full()
        .flex_row()
        .items_start()
        .gap(px(10.))
        .when_some(index, |v, index| {
            v.child(marker(move || {
                SharedString::from((index.get() + 1).to_string())
            }))
        })
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap(px(2.))
                .child(
                    text(move || prop(item, "title"))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(|| theme().foreground),
                )
                .child(
                    text(move || prop(item, "details"))
                        .text_sm()
                        .text_color(|| theme().muted_foreground),
                ),
        )
        .into_element()
}

/// The label and optional description beside a radio, checkbox or switch.
fn choice_copy(title: SharedString, description: Option<&str>) -> AnyElement {
    view()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .child(
            text(title)
                .font_weight(FontWeight::MEDIUM)
                .text_color(|| theme().foreground),
        )
        .when_some(description.map(str::to_owned), |v, d| {
            v.child(text(d).text_sm().text_color(|| theme().muted_foreground))
        })
        .into_element()
}

fn separator(e: &OuiElement) -> AnyElement {
    if string(e, "orientation") == "vertical" {
        view()
            .w(px(1.))
            .h_full()
            .min_h(px(16.))
            .bg(|| theme().border)
            .into_element()
    } else {
        view()
            .w_full()
            .h(px(1.))
            .bg(|| theme().border)
            .into_element()
    }
}

fn card_header(e: &OuiElement) -> AnyElement {
    view()
        .w_full()
        .min_w(px(0.))
        .gap_1()
        .when_some(given(e, "title").map(str::to_owned), |v, title| {
            v.child(
                text(title)
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(|| theme().foreground),
            )
        })
        .when_some(given(e, "subtitle").map(str::to_owned), |v, subtitle| {
            v.child(
                text(subtitle)
                    .text_sm()
                    .text_color(|| theme().muted_foreground),
            )
        })
        .into_element()
}

/// shadcn's Alert: a bordered row with a status mark, a medium title and a
/// muted description. Only errors take colour.
fn callout(e: &OuiElement, dismiss: Option<String>, r: Renderer) -> AnyElement {
    let variant = string(e, "variant");
    let error = variant == "error";
    let mark = match variant {
        "error" => "⨯",
        "warning" => "⚠",
        "success" => "✓",
        "neutral" => "",
        _ => "ℹ",
    };
    let title = shared(e, "title");
    let description = shared(e, "description");
    let ink = move || {
        if error {
            theme().destructive
        } else {
            theme().foreground
        }
    };
    view()
        .w_full()
        .flex_row()
        .items_start()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(px(8.))
        .bg(|| theme().background)
        .border_1()
        .border_color(move || {
            if error {
                theme().destructive
            } else {
                theme().border
            }
        })
        .label(title.clone())
        .when(!mark.is_empty(), |v| v.child(text(mark).text_color(ink)))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap(px(2.))
                .when(!title.is_empty(), |v| {
                    v.child(text(title).font_weight(FontWeight::MEDIUM).text_color(ink))
                })
                .when(!description.is_empty(), |v| {
                    v.child(text(description).text_sm().text_color(move || {
                        if error {
                            theme().destructive
                        } else {
                            theme().muted_foreground
                        }
                    }))
                }),
        )
        .when_some(dismiss, |v, name| {
            v.child(
                button()
                    .accessibility_label(Some(SharedString::from("Dismiss")))
                    .on_press(move || r.update(|s| s.set_binding(&name, Value::Bool(false))))
                    .px_1()
                    .child(text("✕").text_color(|| theme().muted_foreground)),
            )
        })
        .into_element()
}

/// The renderer issues no network requests, so an image is a framed
/// placeholder named by its alt text.
fn image(e: &OuiElement) -> AnyElement {
    let alt = shared(e, "alt");
    view()
        .w_full()
        .h(px(160.))
        .items_center()
        .justify_center()
        .gap_1()
        .px_3()
        .rounded(px(8.))
        .bg(|| theme().muted)
        .border_1()
        .border_color(|| theme().border)
        .label(alt.clone())
        .child(
            text(alt)
                .font_weight(FontWeight::MEDIUM)
                .text_color(|| theme().muted_foreground),
        )
        .when_some(given(e, "src").map(str::to_owned), |v, src| {
            v.child(
                text(src)
                    .text_xs()
                    .number_of_lines(1)
                    .text_color(|| theme().muted_foreground),
            )
        })
        .into_element()
}

fn code_block(language: &str, code: &str) -> AnyElement {
    view()
        .w_full()
        .gap(px(6.))
        .px_3()
        .py(px(10.))
        .rounded(px(8.))
        .bg(|| theme().muted)
        .border_1()
        .border_color(|| theme().border)
        .when(!language.is_empty(), |v| {
            v.child(
                text(language.to_owned())
                    .text_xs()
                    .text_color(|| theme().muted_foreground),
            )
        })
        .child(
            text(code.to_owned())
                .font_family("monospace")
                .text_sm()
                .text_color(|| theme().foreground),
        )
        .into_element()
}

/// A theme colour, read when the binding runs.
type Token = fn() -> AdaptiveColor;

/// shadcn's Badge: outline for neutral, solid destructive for danger and
/// secondary for the other statuses.
fn tag(content: SharedString, variant: &str) -> AnyElement {
    let (fill, ink, edge): (Token, Token, Token) = match variant {
        "danger" => (|| theme().destructive, white, || theme().destructive),
        "neutral" => (
            || theme().background.opacity(0.),
            || theme().foreground,
            || theme().border,
        ),
        _ => (
            || theme().secondary,
            || theme().secondary_foreground,
            || theme().secondary,
        ),
    };
    view()
        .flex_row()
        .items_center()
        .self_start()
        .h(px(20.))
        .px_2()
        .rounded(px(6.))
        .bg(fill)
        .border_1()
        .border_color(edge)
        .label(content.clone())
        .child(
            text(content)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .number_of_lines(1)
                .text_color(ink),
        )
        .into_element()
}

/// Block-level CommonMark subset: ATX headings, paragraphs, bullet and
/// ordered lists, block quotes, fenced code and thematic breaks, with inline
/// emphasis, code spans and links. Links are shown, never opened.
fn markdown(src: &str) -> AnyElement {
    let mut blocks: Vec<AnyElement> = Vec::new();
    let mut para = String::new();
    let mut fence: Option<(String, String)> = None;
    let flush = |blocks: &mut Vec<AnyElement>, para: &mut String| {
        if !para.is_empty() {
            blocks.push(inline(para).into_element());
            para.clear();
        }
    };
    for line in src.lines() {
        let trimmed = line.trim_start();
        if let Some((language, code)) = &mut fence {
            if trimmed.starts_with("```") {
                blocks.push(code_block(language, code.trim_end_matches('\n')));
                fence = None;
            } else {
                code.push_str(line);
                code.push('\n');
            }
            continue;
        }
        if let Some(language) = trimmed.strip_prefix("```") {
            flush(&mut blocks, &mut para);
            fence = Some((language.trim().to_owned(), String::new()));
            continue;
        }
        let level = trimmed.bytes().take_while(|&b| b == b'#').count();
        let block = if trimmed.is_empty() {
            None
        } else if (1..=6).contains(&level) && trimmed[level..].starts_with(' ') {
            let heading = inline(trimmed[level..].trim()).font_weight(FontWeight::SEMIBOLD);
            Some(
                match level {
                    1 => heading.text_2xl(),
                    2 => heading.text_xl(),
                    _ => heading.text_lg(),
                }
                .into_element(),
            )
        } else if matches!(trimmed, "---" | "***" | "___") {
            Some(
                view()
                    .w_full()
                    .h(px(1.))
                    .bg(|| theme().border)
                    .into_element(),
            )
        } else if let Some(item) = ["- ", "* ", "+ "]
            .iter()
            .find_map(|p| trimmed.strip_prefix(p))
        {
            Some(bullet("•", item))
        } else if let Some((n, item)) = trimmed
            .split_once(". ")
            .filter(|(n, _)| !n.is_empty() && n.len() < 4 && n.bytes().all(|b| b.is_ascii_digit()))
        {
            Some(bullet(&format!("{n}."), item))
        } else if let Some(quote) = trimmed.strip_prefix('>') {
            Some(
                view()
                    .w_full()
                    .pl_3()
                    .border_l(px(2.))
                    .border_color(|| theme().border)
                    .child(inline(quote.trim()).text_color(|| theme().muted_foreground))
                    .into_element(),
            )
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(trimmed.trim_end());
            continue;
        };
        flush(&mut blocks, &mut para);
        blocks.extend(block);
    }
    // An unterminated fence is still streaming; show what has arrived.
    if let Some((language, code)) = fence {
        blocks.push(code_block(&language, code.trim_end_matches('\n')));
    }
    flush(&mut blocks, &mut para);
    blocks
        .into_iter()
        .fold(view().w_full().min_w(px(0.)).gap_2(), |v, b| v.child(b))
        .into_element()
}

fn bullet(mark: &str, item: &str) -> AnyElement {
    view()
        .w_full()
        .flex_row()
        .items_start()
        .gap_2()
        .child(text(mark.to_owned()).text_color(|| theme().muted_foreground))
        .child(view().flex_1().min_w(px(0.)).child(inline(item.trim())))
        .into_element()
}

const BOLD: u8 = 1;
const ITALIC: u8 = 2;
const CODE: u8 = 4;
const LINK: u8 = 8;

/// Inline emphasis, code spans and links as nested text spans.
fn inline(src: &str) -> Text {
    let mut spans: Vec<(String, u8)> = Vec::new();
    let mut buf = String::new();
    let mut flags = 0u8;
    let push = |spans: &mut Vec<(String, u8)>, buf: &mut String, flags: u8| {
        if !buf.is_empty() {
            spans.push((std::mem::take(buf), flags));
        }
    };
    let mut rest = src;
    let mut prev = ' ';
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("**") || rest.starts_with("__") {
            push(&mut spans, &mut buf, flags);
            flags ^= BOLD;
            rest = &rest[2..];
            continue;
        }
        let next = rest[c.len_utf8()..].chars().next().unwrap_or(' ');
        let flanking = !(prev.is_alphanumeric() && next.is_alphanumeric());
        if (c == '*' || c == '_') && flanking {
            push(&mut spans, &mut buf, flags);
            flags ^= ITALIC;
            rest = &rest[1..];
            continue;
        }
        if c == '`'
            && let Some(end) = rest[1..].find('`')
        {
            push(&mut spans, &mut buf, flags);
            spans.push((rest[1..1 + end].to_owned(), flags | CODE));
            rest = &rest[end + 2..];
            continue;
        }
        if c == '['
            && let Some(close) = rest.find(']')
            && rest[close..].starts_with("](")
            && let Some(end) = rest[close..].find(')')
        {
            push(&mut spans, &mut buf, flags);
            spans.push((rest[1..close].to_owned(), flags | LINK));
            rest = &rest[close + end + 1..];
            continue;
        }
        let c = if c == '\\' {
            rest = &rest[1..];
            match rest.chars().next() {
                Some(escaped) => escaped,
                None => break,
            }
        } else {
            c
        };
        buf.push(c);
        prev = c;
        rest = &rest[c.len_utf8()..];
    }
    push(&mut spans, &mut buf, flags);
    spans.into_iter().fold(
        text("").min_w(px(0.)).text_color(|| theme().foreground),
        |t, (content, flags)| {
            let mut span = text(content);
            if flags & BOLD != 0 {
                span = span.font_weight(FontWeight::BOLD);
            }
            if flags & ITALIC != 0 {
                span = span.italic();
            }
            if flags & CODE != 0 {
                span = span.font_family("monospace").bg(|| theme().muted);
            }
            if flags & LINK != 0 {
                span = span.underline().text_color(|| theme().primary);
            }
            t.child(span)
        },
    )
}

/// A list of numbers, `NaN` for null or non-numeric items (a gap).
fn numbers(e: &OuiElement, name: &str) -> Arc<[f64]> {
    e.props
        .get(name)
        .and_then(Read::list)
        .unwrap_or_default()
        .iter()
        .map(|v| v.num().unwrap_or(f64::NAN))
        .collect()
}

fn labels(e: &OuiElement) -> Arc<[SharedString]> {
    e.props
        .get("labels")
        .and_then(Read::list)
        .unwrap_or_default()
        .iter()
        .map(display)
        .collect()
}

fn series(row: &Row) -> Vec<(SharedString, Arc<[f64]>)> {
    row.children("series")
        .filter(|s| s.e().name == "Series")
        .map(|s| (shared(s.e(), "category"), numbers(s.e(), "values")))
        .collect()
}

fn band() -> BandScale {
    let mut band = BandScale::default();
    band.padding_inner = percentage(0.28);
    band.padding_outer = percentage(0.14);
    band
}

fn height(e: &OuiElement, default: f64) -> f32 {
    e.props
        .get("height")
        .and_then(Read::num)
        .map_or(default, |h| h.clamp(80., 800.)) as f32
}

/// Axis captions and a legend around a plot.
fn chart(e: &OuiElement, plot: impl IntoElement, legend: &[SharedString]) -> AnyElement {
    let caption = |label: &str| {
        text(label.to_owned())
            .text_xs()
            .text_color(|| theme().muted_foreground)
    };
    let mut key = view().flex_row().flex_wrap().gap_4().w_full();
    for (i, name) in legend.iter().enumerate() {
        key = key.child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .child(
                    view()
                        .w(px(8.))
                        .h(px(8.))
                        .rounded(px(2.))
                        .bg(move || chart_color(i)),
                )
                .child(
                    text(name.clone())
                        .text_xs()
                        .text_color(|| theme().muted_foreground),
                ),
        );
    }
    view()
        .w_full()
        .min_w(px(0.))
        .gap(px(6.))
        .when_some(given(e, "yLabel"), |v, y| v.child(caption(y)))
        .child(plot)
        .when(legend.len() > 1, |v| v.child(key))
        .when_some(given(e, "xLabel"), |v, x| v.child(caption(x)))
        .into_element()
}

fn summary(labels: &[SharedString], series: &[(SharedString, Arc<[f64]>)]) -> SharedString {
    let parts: Vec<String> = series
        .iter()
        .map(|(name, values)| {
            let points: Vec<String> = labels
                .iter()
                .zip(values.iter())
                .map(|(l, v)| format!("{l} {v}"))
                .collect();
            format!("{name}: {}", points.join(", "))
        })
        .collect();
    parts.join("; ").into()
}

/// About one value tick per 36 points of an upright plot's height.
fn value_ticks(height: f32) -> u32 {
    ((height - 24.) / 36.).max(2.) as u32
}

/// Grouped, stacked and grouped-stacked bars, upright or across.
fn bars(row: &Row, horizontal: bool) -> AnyElement {
    let e = row.e();
    let labels = labels(e);
    let series = series(row);
    let stacked = string(e, "variant") == "stacked";
    let groups = e.props.get("stackGroups").and_then(Read::map);
    let ticks = labels.clone();
    let format =
        TickFormat::from_fn(move |i, _| ticks.get(i as usize).cloned().unwrap_or_default());
    let mut p = plot()
        .flex_1()
        .data(Rows::from_columns(labels.len(), []))
        .text_color(|| theme().muted_foreground)
        .accessibility_label(summary(&labels, &series));
    p = if horizontal {
        p.y_scale(Scale::Band(band()))
    } else {
        p.x_scale(Scale::Band(band()))
    };
    let size = if horizontal {
        (labels.len().max(1) * 28 * series.len().max(1)) as f32 + 24.
    } else {
        height(e, 220.)
    }
    .clamp(80., 800.);
    // One value tick per 36 points upright; bars across share a narrow width.
    let ticks = if horizontal { 4 } else { value_ticks(size) };
    p = p.child(
        grid()
            .ticks(ticks)
            .stroke_width(px(1.))
            .stroke_color(|| theme().border),
    );
    for (i, (category, values)) in series.iter().enumerate() {
        let stack = if stacked {
            Some(SharedString::from("all"))
        } else {
            groups
                .and_then(|g| g.get(category.as_ref()))
                .and_then(Value::as_str)
                .map(|s| SharedString::from(s.to_owned()))
        };
        let values = values.clone();
        p = p.child(
            bar()
                .value(RowAccessor::from_fn(move |r| {
                    values.get(r).copied().unwrap_or(f64::NAN)
                }))
                .stack(stack)
                .fill_color(move || chart_color(i)),
        );
    }
    let x = plot_axis().label_class("text-xs pt-1");
    let y = plot_axis()
        .placement(AxisPlacement::Left)
        .label_class("text-xs pr-2");
    p = if horizontal {
        p.child(x.ticks(ticks)).child(y.format(format))
    } else {
        p.child(x.format(format)).child(y.ticks(ticks))
    };
    let left = if horizontal { 72. } else { 44. };
    let names: Vec<_> = series.iter().map(|(n, _)| n.clone()).collect();
    chart(
        e,
        view()
            .w_full()
            .h(px(size))
            .pl(px(left))
            .pb(px(24.))
            .child(p),
        &names,
    )
}

fn lines(row: &Row) -> AnyElement {
    let e = row.e();
    let labels = labels(e);
    let series = series(row);
    let curve = match string(e, "variant") {
        "natural" => Curve::Natural,
        "step" => Curve::StepAfter,
        _ => Curve::Linear,
    };
    let ticks = labels.clone();
    let format =
        TickFormat::from_fn(move |i, _| ticks.get(i as usize).cloned().unwrap_or_default());
    let size = height(e, 220.);
    let mut p = plot()
        .flex_1()
        .data(Rows::from_columns(labels.len(), []))
        .x_scale(Scale::Band(band()))
        .text_color(|| theme().muted_foreground)
        .accessibility_label(summary(&labels, &series))
        .child(
            grid()
                .ticks(value_ticks(size))
                .stroke_width(px(1.))
                .stroke_color(|| theme().border),
        );
    for (i, (_, values)) in series.iter().enumerate() {
        let values = values.clone();
        p = p.child(
            line()
                .y(RowAccessor::from_fn(move |r| {
                    values.get(r).copied().unwrap_or(f64::NAN)
                }))
                .curve(curve)
                .stroke_width(px(2.))
                .stroke_color(move || chart_color(i)),
        );
    }
    p = p
        .child(plot_axis().label_class("text-xs pt-1").format(format))
        .child(
            plot_axis()
                .placement(AxisPlacement::Left)
                .ticks(value_ticks(size))
                .label_class("text-xs pr-2"),
        );
    let names: Vec<_> = series.iter().map(|(n, _)| n.clone()).collect();
    chart(
        e,
        view().w_full().h(px(size)).pl(px(44.)).pb(px(24.)).child(p),
        &names,
    )
}

fn pie_chart(e: &OuiElement) -> AnyElement {
    let labels = labels(e);
    let values: Arc<[f64]> = numbers(e, "values")
        .iter()
        .map(|v| if v.is_finite() { v.max(0.) } else { 0. })
        .collect();
    let semi = string(e, "appearance") == "semiCircular";
    let donut = string(e, "variant") == "donut";
    let label = labels
        .iter()
        .zip(values.iter())
        .map(|(l, v)| format!("{l}: {v}"))
        .collect::<Vec<_>>()
        .join(", ");
    let slices = values.clone();
    let mut slice = pie()
        .value(RowAccessor::from_fn(move |r| {
            slices.get(r).copied().unwrap_or(0.)
        }))
        .slice_class(SliceClass::from_fn(|i| {
            SharedString::from(format!("fill-chart-{}", i % 5 + 1))
        }));
    if donut {
        slice = slice.inner_radius(relative(0.6));
    }
    if semi {
        slice = slice
            .start_angle(Radians(-std::f32::consts::FRAC_PI_2))
            .end_angle(Radians(std::f32::consts::FRAC_PI_2));
    }
    let p = plot()
        .w(px(180.))
        .h(px(if semi { 100. } else { 180. }))
        .data(Rows::from_columns(values.len(), []))
        .accessibility_label(SharedString::from(label))
        .child(slice);
    view()
        .w_full()
        .items_center()
        .gap(px(10.))
        .child(p)
        .child(chart(e, view(), &labels))
        .into_element()
}
