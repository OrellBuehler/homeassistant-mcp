import { createServer } from "node:http";
import { createRequire } from "node:module";

export const TOKEN = "parity-token";

const matches = (route, method, path) =>
  route.method === method &&
  (route.path instanceof RegExp ? route.path.test(path) : route.path === path);

export async function startMock(wsModuleFrom) {
  const { WebSocketServer } = createRequire(wsModuleFrom)("ws");
  let routes = [];
  let wsRoutes = new Map();
  let wsOptions = {};
  let log = [];
  const sockets = new Set();

  const server = createServer((req, reply) => {
    const chunks = [];
    req.on("data", (d) => chunks.push(d));
    req.on("end", () => {
      const body = Buffer.concat(chunks).toString("utf8");
      const url = new URL(req.url, "http://mock");
      log.push({
        kind: "http",
        method: req.method,
        url: url.pathname + url.search,
        authorization: req.headers.authorization,
        accept: req.headers.accept,
        contentType: req.headers["content-type"],
        body,
      });
      const route = routes.find((r) => matches(r, req.method, url.pathname));
      if (!route) {
        reply.writeHead(404, { "Content-Type": "application/json" });
        return reply.end(
          JSON.stringify({ message: `no fixture for ${req.method} ${url.pathname}` }),
        );
      }
      let response = route.response;
      if (response && response.__sequence) {
        route.hits = (route.hits ?? 0) + 1;
        response = response.__sequence[Math.min(route.hits, response.__sequence.length) - 1];
      }
      if (response && response.hang) return;
      if (response && response.destroy) return req.socket.destroy();
      if (response && (response.stall || response.truncate)) {
        reply.writeHead(200, { "Content-Type": "application/json", "Content-Length": "1000" });
        reply.write('{"a":');
        if (response.truncate) setTimeout(() => req.socket.destroy(), 50);
        return;
      }
      if (response && response.__res) {
        const { status, body: payload, headers } = response;
        const isText = typeof payload === "string";
        reply.writeHead(status, {
          ...(payload === undefined || payload === ""
            ? {}
            : { "Content-Type": isText ? "text/plain; charset=utf-8" : "application/json" }),
          ...headers,
        });
        return reply.end(payload === undefined ? "" : isText ? payload : JSON.stringify(payload));
      }
      reply.writeHead(200, { "Content-Type": "application/json" });
      reply.end(JSON.stringify(response));
    });
  });

  const wss = new WebSocketServer({ noServer: true });
  server.on("upgrade", (req, socket, head) => {
    const url = new URL(req.url, "http://mock");
    log.push({ kind: "ws", event: "connect", path: url.pathname + url.search });
    if (wsOptions.connect === "http401") {
      socket.write("HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
      return socket.destroy();
    }
    if (wsOptions.connect === "drop") return socket.destroy();
    wss.handleUpgrade(req, socket, head, (ws) => {
      sockets.add(ws);
      ws.on("close", (code) => {
        sockets.delete(ws);
        log.push({ kind: "ws", event: "close", code });
      });
      ws.on("error", () => {});
      const sendRaw = (m) => ws.send(typeof m === "string" ? m : JSON.stringify(m));
      const auth = wsOptions.auth ?? "ok";
      if (auth !== "none") sendRaw({ type: "auth_required", ha_version: "2026.1.0" });
      if (auth === "silent") return;
      ws.on("message", (data, isBinary) => {
        const text = data.toString();
        let msg;
        try {
          msg = JSON.parse(text);
        } catch {
          log.push({ kind: "ws", event: "recv", raw: text });
          return;
        }
        log.push({ kind: "ws", event: "recv", msg });
        if (msg.type === "auth") {
          if (auth === "invalid" || msg.access_token !== TOKEN)
            return sendRaw({ type: "auth_invalid", message: "Invalid access token or password" });
          if (auth === "invalid-nomessage") return sendRaw({ type: "auth_invalid" });
          if (auth === "no-reply") return;
          return sendRaw({ type: "auth_ok", ha_version: "2026.1.0" });
        }
        const spec = wsRoutes.get(msg.type) ?? {
          error: { code: "unknown_command", message: "Unknown command." },
        };
        const id = msg.id;
        if (spec.hang) return;
        if (spec.close) return ws.close(spec.close === true ? 1000 : spec.close);
        if (spec.terminate) return ws.terminate();
        if (spec.send) {
          for (const m of spec.send)
            sendRaw(typeof m === "string" ? m : { ...m, id: m.id === "$id" ? id : m.id });
          return;
        }
        if (spec.error) return sendRaw({ id, type: "result", success: false, error: spec.error });
        sendRaw({ id, type: "result", success: true, result: spec.result });
      });
    });
  });

  for (let attempt = 0; ; attempt++) {
    const port = 20000 + Math.floor(Math.random() * 30000);
    const listening = await new Promise((resolve) => {
      server.once("error", () => resolve(false));
      server.listen(port, "127.0.0.1", () => resolve(true));
    });
    if (listening) break;
    if (attempt >= 20) throw new Error("no free port for the mock server");
  }
  const origin = `http://127.0.0.1:${server.address().port}`;

  return {
    origin,
    setCase(next) {
      routes = [];
      wsRoutes = new Map();
      wsOptions = {};
      for (const r of next) {
        if (r.kind === "http") routes.push({ ...r, hits: 0 });
        else if (r.kind === "ws") wsRoutes.set(r.type, r.spec);
        else if (r.kind === "wsopt") wsOptions = { ...wsOptions, ...r.options };
      }
      log = [];
    },
    async take() {
      await new Promise((r) => setTimeout(r, 40));
      for (let i = 0; i < 40 && sockets.size > 0; i++) {
        await new Promise((r) => setTimeout(r, 10));
      }
      const out = log;
      log = [];
      const closes = out.filter((e) => e.event === "close");
      return [...out.filter((e) => e.event !== "close"), ...closes];
    },
    close: () =>
      new Promise((resolve) => {
        for (const ws of sockets) ws.terminate();
        server.closeAllConnections?.();
        server.close(resolve);
      }),
  };
}
