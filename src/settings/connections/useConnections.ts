import { useEffect, useState } from "react";
import type { GoogleStatus } from "../../google/types";
import type { AccountStatus } from "../../inbox/types";
import { loadJiraAccount, useSavedJiraAccount } from "../../jira/jiraAccount";
import { invoke, isRemote } from "../../transport";
import { isLinked } from "../MessagingAccountCard";
import type { SlackStatus } from "../SlackSettings";
import { type Service, type ServiceId, SERVICES } from "./services";

const CHECKED_KEY = "checkedConnections";

// "unknown": Harness could not tell, so the service's page shows, with the reason.
type Connection = "connected" | "not connected" | "unknown";

function savedChecks(): ServiceId[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(CHECKED_KEY) ?? "[]");
    return SERVICES.map((s) => s.id).filter((id) => Array.isArray(saved) && saved.includes(id));
  } catch {
    return [];
  }
}

function isConnected(service: ServiceId): Promise<boolean> {
  if (service === "slack") return invoke<SlackStatus>("slack_status").then((s) => !!s?.workspace);
  if (service === "google") return invoke<GoogleStatus>("google_status").then((s) => !!s?.email);
  return invoke<AccountStatus>(`${service}_status`).then((s) => !!s && isLinked(s));
}

// The services the user can connect, which of them are, and which are checked on the Connections page, so have a settings
// page. A connected service is always checked, and stays so after it is disconnected on its own page. The checks are kept on
// this device.
export function useConnections(messagingEnabled: boolean) {
  const [connections, setConnections] = useState<Partial<Record<ServiceId, Connection>>>({});
  const [checks, setChecks] = useState(savedChecks);
  const jiraAccount = useSavedJiraAccount();
  const services = SERVICES.filter((s) => messagingEnabled || !s.messaging);

  const setChecked = (service: ServiceId, on: boolean) => setChecks((c) => (c.includes(service) === on ? c : on ? [...c, service] : c.filter((id) => id !== service)));
  const setConnection = (service: ServiceId, connection: Connection) => {
    setConnections((c) => (c[service] === connection ? c : { ...c, [service]: connection }));
    if (connection === "connected") setChecked(service, true);
  };
  const showConnected = (service: ServiceId) => (is: boolean) => setConnection(service, is ? "connected" : "not connected");

  useEffect(() => localStorage.setItem(CHECKED_KEY, JSON.stringify(checks)), [checks]);
  useEffect(() => {
    loadJiraAccount().catch(() => setConnection("jira", "unknown"));
  }, []);
  useEffect(() => {
    if (jiraAccount !== undefined) showConnected("jira")(jiraAccount !== null);
  }, [jiraAccount]);
  useEffect(() => {
    for (const { id } of services) if (id !== "jira") isConnected(id).then(showConnected(id), () => setConnection(id, "unknown"));
  }, [messagingEnabled]);

  // Unchecks a service, and stops its sign-in if one is under way. One whose state is unknown may be connected, where
  // stopping would disconnect it.
  function uncheck({ id, cancelCommand }: Service) {
    if (cancelCommand && connections[id] === "not connected" && !isRemote) invoke(cancelCommand).catch(() => {});
    setConnection(id, "not connected");
    setChecked(id, false);
  }

  return {
    services,
    connections,
    isChecked: (service: ServiceId) => checks.includes(service) || connections[service] === "unknown",
    check: (service: ServiceId) => setChecked(service, true),
    uncheck,
    showConnected,
  };
}
export type Connections = ReturnType<typeof useConnections>;
