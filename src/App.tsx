import { useChanges } from "./infra/useChanges";
import { Router } from "./router";

/** The application: the core's changes listened to, and the view the router shows. */
export function App() {
  // ADR-002: one listener marks stale what the core's changes touch, for every view.
  useChanges();
  return <Router />;
}
