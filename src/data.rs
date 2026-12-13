use crate::mount::{items, string};
use nsh_base::{
    DataTableAlign, DataTableCell, DataTableColumn, DataTableStyles, data_table,
    plot::{
        AxisPlacement, BandScale, PlotAccessibilityValue, Scale, TickFormat, TooltipPlacement, bar,
        grid, plot, plot_axis,
    },
    text_view::PartStyle,
    theme,
};
use nsh_core::{
    element::{RowAccessor, Rows, StyleRefinement},
    prelude::*,
};
use openui::Value;
use std::sync::Arc;

// Retain the evaluated arrays, not the element or a materialized copy of the rows.
fn array(e: &openui::Element, name: &str) -> Arc<[Value]> {
    match e.prop(name) {
        Some(Value::Array(values)) => values.clone(),
        _ => Arc::default(),
    }
}

fn display(value: &Value) -> SharedString {
    match value {
        Value::String(s) => s.clone().into(),
        _ => value.to_js_string().into(),
    }
}

pub(crate) fn table(e: &openui::Element) -> AnyElement {
    const HEADER: f32 = 42.;
    const ROW: f32 = 34.;
    let mut columns = Vec::new();
    let mut data = Vec::new();
    let mut count = 0;
    for col in items(e, "columns").filter(|c| c.component() == "Col") {
        let values = array(col, "data");
        count = count.max(values.len());
        let numeric = string(col, "type") == "number";
        let mut column = DataTableColumn::default();
        column.key = columns.len().to_string().into();
        column.title = col.prop("label").map(display);
        column.width = Some(px(88.));
        column.min_width = column.width;
        column.grow = Some(1.);
        if numeric {
            column.align = DataTableAlign::End;
        }
        columns.push(column);
        data.push((values, numeric));
    }
    if columns.is_empty() {
        return view().into_element();
    }

    let mut styles = DataTableStyles::default();
    styles.header = Some(PartStyle(
        StyleRefinement::default().bg(|| theme().muted).into(),
    ));
    styles.header_cell = Some(PartStyle(
        StyleRefinement::default()
            .px(px(10.))
            .font_weight(FontWeight::MEDIUM)
            .into(),
    ));
    styles.row_odd = Some(PartStyle(
        StyleRefinement::default()
            .bg(|| theme().muted.opacity(0.45))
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
        .stripe(true)
        .styles(styles)
        .text_color(|| theme().foreground)
        .w_full()
        .h(px(HEADER + ROW * count.min(8) as f32))
        .flex_shrink_0()
        // DataTable recycles cells. Format only the visible part of ragged columns.
        .render_cell(move |cell: &DataTableCell| {
            let (values, numeric) = &data[cell.column as usize];
            text(
                values
                    .get(cell.row as usize)
                    .map(display)
                    .unwrap_or_default(),
            )
            .number_of_lines(1)
            .w_full()
            .px(px(10.))
            .when(*numeric, |t| t.text_right())
        })
        .into_element()
}

pub(crate) fn chart(e: &openui::Element) -> AnyElement {
    let labels = array(e, "labels");
    let horizontal = string(e, "variant") == "horizontal";
    let height = e
        .prop("height")
        .and_then(Value::as_f64)
        .unwrap_or(180.)
        .clamp(80., 800.) as f32;
    let mut plots = view().flex_row().flex_wrap().gap(px(12.));
    for (index, series) in items(e, "series")
        .filter(|s| s.component() == "Series")
        .enumerate()
    {
        plots = plots.child(series_plot(
            series,
            labels.clone(),
            index,
            horizontal,
            height,
        ));
    }
    let caption = |value: &Value| {
        text(display(value))
            .text_xs()
            .text_color(|| theme().muted_foreground)
    };
    view()
        .w_full()
        .gap(px(6.))
        .when_some(e.prop("yLabel").filter(|v| v.as_str().is_some()), |v, y| {
            v.child(caption(y))
        })
        .child(plots)
        .when_some(e.prop("xLabel").filter(|v| v.as_str().is_some()), |v, x| {
            v.child(caption(x))
        })
        .into_element()
}

fn series_plot(
    series: &openui::Element,
    labels: Arc<[Value]>,
    index: usize,
    horizontal: bool,
    height: f32,
) -> impl IntoElement {
    let title = series.prop("category").map(display).unwrap_or_default();
    let values = array(series, "values");
    let count = labels.len().min(values.len());
    let mut band = BandScale::default();
    band.padding_inner = percentage(0.28);
    band.padding_outer = percentage(0.14);
    // Format by index, rather than deduplicating repeated labels in a band domain.
    let ticks = labels.clone();
    let format = TickFormat::from_fn(move |row, _| display(&ticks[row as usize]));
    let left = if horizontal { 68. } else { 44. };
    let width = signal(128.0_f32);
    let x_ticks = move || ((width.get() - left) / 44.).max(2.) as u32;
    let y_ticks = ((height - 24.) / if horizontal { 18. } else { 32. }).max(2.) as u32;
    let x = plot_axis().ticks(x_ticks).label_class("text-xs pt-1");
    let y = plot_axis()
        .placement(AxisPlacement::Left)
        .ticks(y_ticks)
        .label_class("text-xs pr-2");
    let lines = grid().stroke_width(px(1.)).stroke_color(|| theme().border);
    let hovered = signal(None::<SharedString>);
    let numbers = values.clone();
    let bars = bar()
        .value(RowAccessor::from_fn(move |i| {
            numbers[i].as_f64().unwrap_or_default()
        }))
        .fill_color(move || {
            let t = theme();
            [t.chart_1, t.chart_2, t.chart_3, t.chart_4, t.chart_5][index % 5]
        });
    let plot = plot()
        .flex_1()
        .data(Rows::from_columns(count, []))
        .text_color(|| theme().muted_foreground)
        .accessibility_label(title.clone())
        .accessibility_value(move || {
            hovered.get().map(|value| PlotAccessibilityValue {
                text: Some(value),
                ..Default::default()
            })
        })
        .on_hover_change(move |row: &Option<u32>| {
            hovered.set(row.map(|row| {
                let i = row as usize;
                format!("{}: {}", display(&labels[i]), display(&values[i])).into()
            }));
        })
        .tooltip_placement(TooltipPlacement::Pointer)
        .tooltip_offset(px(6.))
        .tooltip_content(
            view()
                .px(px(8.))
                .py(px(4.))
                .rounded_md()
                .bg(|| theme().popover)
                .child(
                    text(move || hovered.get().unwrap_or_default())
                        .text_xs()
                        .text_color(|| theme().popover_foreground),
                ),
        );
    // NSH infers the linear domain from each bar's value and zero base, including negatives.
    let plot = if horizontal {
        plot.y_scale(Scale::Band(band))
            .child(lines.ticks(x_ticks))
            .child(bars)
            .child(x)
            .child(y.format(format))
    } else {
        plot.x_scale(Scale::Band(band))
            .child(lines.ticks(y_ticks))
            .child(bars)
            .child(x.format(format))
            .child(y)
    };
    view()
        .min_w(px(128.))
        .flex_grow(1.)
        .gap(px(4.))
        .child(
            text(title)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(|| theme().foreground),
        )
        .child(
            view()
                .h(px(height))
                .pl(px(left))
                .pb(px(24.))
                .on_layout(move |bounds: &Bounds<Points>| width.set(bounds.size.width.0))
                .child(plot),
        )
}
