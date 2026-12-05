const route =
  (method) =>
  (path, response, opts = {}) => ({
    kind: "http",
    method,
    path,
    response,
    ...opts,
  });

export const get = route("GET");
export const post = route("POST");
export const put = route("PUT");
export const del = route("DELETE");

export const res = (status, body, headers = {}) => ({ __res: true, status, body, headers });
export const text = (body, headers = {}) => res(200, body, headers);
export const hang = () => ({ hang: true });
export const destroy = () => ({ destroy: true });
export const stall = () => ({ stall: true });
export const truncate = () => ({ truncate: true });

export const wsResult = (type, result) => ({ kind: "ws", type, spec: { result } });
export const wsError = (type, code, message) => ({
  kind: "ws",
  type,
  spec: { error: { code, message } },
});
export const wsSend = (type, ...messages) => ({ kind: "ws", type, spec: { send: messages } });
export const wsHang = (type) => ({ kind: "ws", type, spec: { hang: true } });
export const wsClose = (type) => ({ kind: "ws", type, spec: { close: true } });
export const wsTerminate = (type) => ({ kind: "ws", type, spec: { terminate: true } });
export const wsOptions = (options) => ({ kind: "wsopt", options });

export const c = (tool, args = {}, routes = [], label = "", opts = {}) => ({
  tool,
  args,
  routes,
  label,
  ...opts,
});

export const sequence = (...responses) => ({ __sequence: responses });

export const omitted = (cases) => {
  const seen = new Set();
  const out = [];
  for (const item of cases) {
    if (item.side === "refused" || item.noOmit) continue;
    item.routes.forEach((r, i) => {
      if (r.kind !== "ws" || !("result" in r.spec) || r.spec.result === undefined) return;
      const key = `${item.tool}|${r.type}`;
      if (seen.has(key)) return;
      seen.add(key);
      const routes = item.routes.map((x, j) => (j === i ? wsResult(r.type, undefined) : x));
      out.push({ ...item, routes, label: `result omitted (${r.type})`, expectWs: r.type });
    });
  }
  return out;
};
