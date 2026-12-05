import { spawn } from "node:child_process";

export class Rpc {
  constructor(command, args, env) {
    this.proc = spawn(command, args, { env, stdio: ["pipe", "pipe", "pipe"] });
    this.pending = new Map();
    this.nextId = 1;
    this.stderr = "";
    this.exited = false;
    this.exit = new Promise((resolve) =>
      this.proc.on("exit", (code, signal) => {
        this.exited = true;
        for (const [id, waiter] of this.pending) {
          this.pending.delete(id);
          waiter({ error: { message: `process exited (code ${code}, signal ${signal})` }, id });
        }
        resolve({ code, signal });
      }),
    );
    let buf = "";
    this.proc.stdout.on("data", (d) => {
      buf += d;
      let i;
      while ((i = buf.indexOf("\n")) >= 0) {
        const line = buf.slice(0, i).trim();
        buf = buf.slice(i + 1);
        if (!line) continue;
        const msg = JSON.parse(line);
        const waiter = this.pending.get(msg.id);
        if (waiter) {
          this.pending.delete(msg.id);
          waiter(msg);
        }
      }
    });
    this.proc.stderr.on("data", (d) => (this.stderr += d));
  }

  request(method, params, timeoutMs = 40000) {
    const id = this.nextId++;
    const message = { jsonrpc: "2.0", id, method, ...(params === undefined ? {} : { params }) };
    if (this.exited) return Promise.resolve({ error: { message: "process exited" }, id });
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`timeout waiting for ${method}`));
      }, timeoutMs);
      this.pending.set(id, (msg) => {
        clearTimeout(timer);
        resolve(msg);
      });
      this.proc.stdin.write(JSON.stringify(message) + "\n");
    });
  }

  notify(method, params) {
    this.proc.stdin.write(
      JSON.stringify({ jsonrpc: "2.0", method, ...(params ? { params } : {}) }) + "\n",
    );
  }

  async initialize() {
    const started = performance.now();
    const response = await this.request("initialize", {
      protocolVersion: "2025-06-18",
      capabilities: {},
      clientInfo: { name: "parity", version: "1" },
    });
    this.startupMs = performance.now() - started;
    this.notify("notifications/initialized");
    return response;
  }

  async close() {
    this.proc.stdin.end();
    const timer = setTimeout(() => this.proc.kill(), 3000);
    await this.exit;
    clearTimeout(timer);
  }
}
