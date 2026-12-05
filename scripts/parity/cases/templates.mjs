import { c, post, res, text } from "../lib.mjs";

export default [
  c(
    "render_template",
    { template: "{{ states('sensor.temp') }}" },
    [post("/api/template", "21.5")],
    "plain text result",
  ),
  c(
    "render_template",
    { template: "{{ x }}", variables: { x: 1 } },
    [post("/api/template", "1")],
    "with variables",
  ),
  c(
    "render_template",
    { template: "{{ x }}", variables: {} },
    [post("/api/template", "")],
    "empty variables are sent",
  ),
  c(
    "render_template",
    {
      template: "{{ x }}",
      variables: {
        b: 1.0,
        a: [1, 2.5, null],
        2: "two",
        1: "one",
        n: { deep: true },
        e: 1e-7,
        big: 12345678901234567890,
        z: 1e21,
      },
    },
    [post("/api/template", "ok")],
    "variables formatting",
  ),
  c(
    "render_template",
    { template: '{{ "quote" }} ünï 😀 \\ \n\t\u0001', extra: "dropped" },
    [post("/api/template", "ok")],
    "escapes",
  ),
  c("render_template", { template: "" }, [post("/api/template", "")], "empty template"),
  c(
    "render_template",
    { template: "{{ [1,2] }}" },
    [post("/api/template", [1, 2])],
    "json response stays text",
  ),
  c(
    "render_template",
    { template: "{{ x }}" },
    [post("/api/template", res(400, { message: "TemplateSyntaxError: unexpected" }))],
    "400",
  ),
  c("render_template", { template: "{{ x }}" }, [post("/api/template", res(500, "boom"))], "500"),
  c(
    "render_template",
    { template: "{{ x }}" },
    [post("/api/template", res(204, undefined))],
    "204",
  ),
  c("render_template", { template: "{{ x }}" }, [], "no route"),
  c("render_template", { template: "x", variables: null }, [], "null variables"),
  c("render_template", { template: "x", variables: [] }, [], "array variables"),
  c("render_template", { template: 5 }, [], "numeric template"),
  c(
    "render_template",
    { template: "x" },
    [post("/api/template", text("<html>", { "Content-Type": "text/html" }))],
    "html",
  ),
];
