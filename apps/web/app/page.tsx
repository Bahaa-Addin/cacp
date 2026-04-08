import { DashboardControls } from "../components/dashboard-controls"
import { fetchDashboard } from "../lib/api"

function formatTimestamp(value: string | null): string {
  if (!value) {
    return "Not finished"
  }

  return new Intl.DateTimeFormat("en", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(value))
}

export default async function HomePage() {
  const dashboard = await fetchDashboard()

  return (
    <main className="page-shell">
      <section className="hero-panel">
        <div>
          <p className="eyebrow">Coding Agent Control Plane</p>
          <h1>
            Observe runs, artifacts, and worker activity from one beta-ready
            surface.
          </h1>
          <p className="hero-copy">
            This first slice wires the control-plane dashboard to a Fastify API,
            a separate worker runtime, Postgres-backed state, and adapter-driven
            artifact storage.
          </p>
        </div>
        <DashboardControls />
      </section>

      {dashboard.error ? (
        <section className="notice-panel">
          <strong>API unavailable.</strong> {dashboard.error}
        </section>
      ) : null}

      <section className="grid">
        <article className="card">
          <p className="card-label">Workspace</p>
          <h2>{dashboard.project?.name ?? "Waiting for seeded project"}</h2>
          <p>
            {dashboard.project?.description ??
              "Start the API to seed the local demo workspace."}
          </p>
        </article>
        <article className="card">
          <p className="card-label">Recent runs</p>
          <h2>{dashboard.runs.length}</h2>
          <p>
            Queued, running, completed, and failed runs stay visible instead of
            disappearing into prompts.
          </p>
        </article>
        <article className="card">
          <p className="card-label">Recent events</p>
          <h2>{dashboard.events.length}</h2>
          <p>
            Each lifecycle step records a structured event that the operator can
            inspect later.
          </p>
        </article>
        <article className="card">
          <p className="card-label">Infra contract</p>
          <h2>{dashboard.infra.queue}</h2>
          <p>
            Database: {dashboard.infra.database} · Worker:{" "}
            {dashboard.infra.worker} · Storage:{" "}
            {dashboard.infra.artifactStorage}
          </p>
        </article>
      </section>

      <section className="detail-grid">
        <article className="panel">
          <div className="panel-header">
            <div>
              <p className="card-label">Runs</p>
              <h3>Latest workflow activity</h3>
            </div>
          </div>
          <div className="list">
            {dashboard.runs.length === 0 ? (
              <p className="empty-state">
                No runs yet. Start the demo workflow to see the worker pick one
                up.
              </p>
            ) : (
              dashboard.runs.map((run) => (
                <div className="list-item" key={run.id}>
                  <div>
                    <strong>{run.title}</strong>
                    <p>{run.summary}</p>
                  </div>
                  <div className="meta">
                    <span className={`status-pill status-${run.status}`}>
                      {run.status}
                    </span>
                    <code>{run.id}</code>
                    <span>
                      {formatTimestamp(run.completedAt ?? run.createdAt)}
                    </span>
                  </div>
                </div>
              ))
            )}
          </div>
        </article>

        <article className="panel">
          <div className="panel-header">
            <div>
              <p className="card-label">Events</p>
              <h3>Structured timeline</h3>
            </div>
          </div>
          <div className="list">
            {dashboard.events.length === 0 ? (
              <p className="empty-state">
                Run events will appear here after the API and worker record
                them.
              </p>
            ) : (
              dashboard.events.map((event) => (
                <div className="list-item" key={event.id}>
                  <div>
                    <strong>{event.type}</strong>
                    <p>{event.message}</p>
                  </div>
                  <div className="meta">
                    <span>{event.source}</span>
                    <span className={`level-pill level-${event.level}`}>
                      {event.level}
                    </span>
                    <span>{formatTimestamp(event.createdAt)}</span>
                  </div>
                </div>
              ))
            )}
          </div>
        </article>
      </section>
    </main>
  )
}
