"use client"

import { useRouter } from "next/navigation"
import { useState, useTransition } from "react"
import { createDemoRun } from "../lib/api"

export function DashboardControls() {
  const router = useRouter()
  const [pending, startTransition] = useTransition()
  const [error, setError] = useState<string | null>(null)

  function handleCreateRun() {
    startTransition(async () => {
      try {
        setError(null)
        await createDemoRun()
        router.refresh()
      } catch (caught) {
        setError(
          caught instanceof Error
            ? caught.message
            : "Could not create a demo run",
        )
      }
    })
  }

  return (
    <div className="dashboard-actions">
      <button
        className="primary-action"
        disabled={pending}
        onClick={handleCreateRun}
        type="button"
      >
        {pending ? "Queueing demo run..." : "Start demo run"}
      </button>
      <button
        className="secondary-action"
        onClick={() => router.refresh()}
        type="button"
      >
        Refresh dashboard
      </button>
      {error ? <p className="inline-error">{error}</p> : null}
    </div>
  )
}
