import { definePlugin, onError, onRequest, onResponse, type H3Event } from "h3";

/**
 * Logs one line per request: time, method, path, status, duration, and the device
 * that made it. Never logs headers or bodies, so tokens and saves stay out of logs.
 * Registered as a plugin so it runs before the auth middleware and logs 401s too.
 */
export const logger = definePlugin((h3) => {
  const log = (event: H3Event, status: number, note = "") => {
    const ms = (performance.now() - (event.context.startedAt as number)).toFixed(1);
    const who = event.context.master ? "master" : (event.context.deviceId ?? "-");
    console.log(
      `${new Date().toISOString()} ${event.req.method} ${event.url.pathname} ${status} ${ms}ms ${who}${note}`,
    );
  };
  h3.use(onRequest((event) => void (event.context.startedAt = performance.now())));
  h3.use(onResponse((response, event) => log(event, response.status)));
  // Thrown errors (HTTPError or crashes) skip onResponse, so log them here.
  h3.use(onError((error, event) => log(event, error.status ?? 500, ` ${error.message}`)));
});
