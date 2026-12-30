import { useState } from "react";
import {
  ApiClientError,
  issueProviderToken,
  errorMessage,
  fetchVault,
  formatTimestamp,
  publishChanges,
  readActiveVault,
  readersForPath,
  revokeProviderToken,
  type QueuedChange,
  type VaultData,
} from "./api";
import {
  buildCreateRequest,
  buildNextRotationState,
  classifyUnclearPublish,
  manualRevokeCommand,
  parseRotationMetadata,
  providerLabel,
  secretRotationKey,
  truncateError,
  type PendingRevocation,
  type RotationMetadata,
} from "./rotation";

type StepStatus = "pending" | "active" | "done" | "error" | "skipped";

type RotationStep = {
  id: string;
  label: string;
  status: StepStatus;
  detail?: string;
};

type RotationModalProps = {
  secretPath: string;
  rotation: RotationMetadata;
  vault: VaultData;
  token: string;
  extraPeers: string[];
  queueLength: number;
  onLockCloseChange: (locked: boolean) => void;
  onVaultUpdated: (nextVault: VaultData) => void;
  onCopy: (label: string, text: string) => void;
  onClose: () => void;
  onNotify: (kind: "success" | "error", message: string) => void;
};

function buildInitialSteps(rotation: RotationMetadata): RotationStep[] {
  let revokeLabel = "Keep current token active";
  let revokeDetail = "No expired previous token to revoke yet";
  let revokeStatus: StepStatus = "skipped";
  if (rotation.previous) {
    revokeLabel = `Revoke expired previous token (${rotation.previous.external_id})`;
    revokeDetail = "Keep current token active for in-flight workers";
    revokeStatus = "pending";
  }

  return [
    {
      id: "sync",
      label: "Sync latest vault from peers",
      status: "pending",
      detail: "Fetch latest revision and re-check rotation state",
    },
    {
      id: "mint",
      label: `Create new ${providerLabel(rotation.provider)}`,
      status: "pending",
      detail: `Target app: ${rotation.config.app}`,
    },
    {
      id: "publish",
      label: "Publish updated secret and metadata",
      status: "pending",
      detail: "Update secret value and rotation state atomically",
    },
    {
      id: "revoke",
      label: revokeLabel,
      status: revokeStatus,
      detail: revokeDetail,
    },
  ];
}

export function RotationModal({
  secretPath,
  rotation,
  vault,
  token,
  extraPeers,
  queueLength,
  onLockCloseChange,
  onVaultUpdated,
  onCopy,
  onClose,
  onNotify,
}: RotationModalProps) {
  const [running, setRunning] = useState(false);
  const [steps, setSteps] = useState<RotationStep[]>(() => buildInitialSteps(rotation));
  const [completedVersion, setCompletedVersion] = useState<number | null>(null);
  const [manualRecoveryId, setManualRecoveryId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [activeRotation, setActiveRotation] = useState<RotationMetadata>(rotation);
  const [activeVault, setActiveVault] = useState<VaultData>(vault);

  const credentialValue = activeVault.secrets[activeRotation.credential_path] ?? "";
  const hasCredential = Boolean(credentialValue.trim());
  const credentialReaders = readersForPath(activeRotation.credential_path, activeVault.members);
  const credentialExposedToNonAdmin = credentialReaders.some(
    (id) => !activeVault.admin_ids.includes(id),
  );
  const canStartRotation = !running && queueLength === 0 && hasCredential && !credentialExposedToNonAdmin;

  function setBusyState(nextRunning: boolean, nextRecoveryId: string | null = manualRecoveryId) {
    setRunning(nextRunning);
    onLockCloseChange(nextRunning || nextRecoveryId !== null);
  }

  function updateStep(id: string, status: StepStatus, detail?: string) {
    setSteps((prev) =>
      prev.map((step) => (step.id === id ? { ...step, status, detail } : step)),
    );
  }

  function setStepLabel(id: string, label: string, status: StepStatus, detail?: string) {
    setSteps((prev) =>
      prev.map((step) => (step.id === id ? { ...step, label, status, detail } : step)),
    );
  }

  async function publishMetadataOnly(
    targetVault: VaultData,
    nextRotation: RotationMetadata,
  ): Promise<VaultData> {
    const key = secretRotationKey(secretPath);
    const changes: QueuedChange[] = [
      {
        uid: "rot-meta",
        type: "set_metadata",
        color: "update",
        key,
        value: JSON.stringify(nextRotation),
      },
    ];

    await publishChanges(
      token,
      targetVault.admins_version,
      targetVault.version,
      changes,
      targetVault.persistent_node_ids,
      extraPeers,
    );

    let refreshed: VaultData;
    try {
      refreshed = await readActiveVault(token, targetVault.persistent_node_ids);
    } catch {
      refreshed = await fetchVault(token, extraPeers);
    }

    setActiveVault(refreshed);
    setActiveRotation(nextRotation);
    onVaultUpdated(refreshed);
    return refreshed;
  }

  async function syncLatestRotation(): Promise<{
    syncedVault: VaultData;
    syncedRotation: RotationMetadata;
    syncedCredential: string;
  }> {
    const syncedVault = await fetchVault(token, extraPeers);
    setActiveVault(syncedVault);
    onVaultUpdated(syncedVault);

    const key = secretRotationKey(secretPath);
    const latest = parseRotationMetadata(syncedVault.metadata[key]);
    if (!latest) {
      throw new Error("Rotation configuration was removed in a newer vault revision.");
    }

    setActiveRotation(latest);
    const syncedCredential = (syncedVault.secrets[latest.credential_path] ?? "").trim();
    return { syncedVault, syncedRotation: latest, syncedCredential };
  }

  async function handleStartRotation() {
    if (!canStartRotation) {
      return;
    }

    setManualRecoveryId(null);
    setBusyState(true, null);
    setActionError(null);
    setCompletedVersion(null);

    const nextSteps = buildInitialSteps(activeRotation);
    nextSteps[0] = { ...nextSteps[0], status: "active" };
    setSteps(nextSteps);

    // Step 1: Sync latest vault and re-read authoritative rotation metadata
    let syncedVault: VaultData;
    let syncedRotation: RotationMetadata;
    let syncedCredential: string;
    try {
      const synced = await syncLatestRotation();
      syncedVault = synced.syncedVault;
      syncedRotation = synced.syncedRotation;
      syncedCredential = synced.syncedCredential;

      if (!syncedCredential) {
        throw new Error(`Maintenance credential ${syncedRotation.credential_path} is missing.`);
      }

      const latestReaders = readersForPath(syncedRotation.credential_path, syncedVault.members);
      if (latestReaders.some((id) => !syncedVault.admin_ids.includes(id))) {
        throw new Error(
          `Maintenance credential ${syncedRotation.credential_path} is readable by non-admin members.`,
        );
      }

      if (syncedRotation.previous) {
        setStepLabel(
          "revoke",
          `Revoke expired previous token (${syncedRotation.previous.external_id})`,
          "pending",
          "Keep current token active for in-flight workers",
        );
      } else {
        setStepLabel(
          "revoke",
          "Keep current token active",
          "skipped",
          "No expired previous token to revoke yet",
        );
      }

      updateStep("sync", "done", `Version ${syncedVault.version}`);
    } catch (error) {
      const msg = errorMessage(error, "Failed to sync latest vault.");
      updateStep("sync", "error", msg);
      setActionError(msg);
      setBusyState(false, null);
      return;
    }

    // Step 2: Mint new token via provider
    updateStep("mint", "active");
    const nowSeconds = Math.floor(Date.now() / 1000);
    const createRequest = buildCreateRequest(syncedRotation, syncedCredential, secretPath, nowSeconds);
    let created: { secret_value: string; external_id: string };
    try {
      created = await issueProviderToken(token, createRequest, extraPeers);
      updateStep("mint", "done", `Token ID: ${created.external_id}`);
    } catch (error) {
      const msg = errorMessage(error, "Failed to create new token.");
      const isDefinitiveReject =
        error instanceof ApiClientError && (error.status === 400 || error.status === 401);
      if (isDefinitiveReject) {
        updateStep("mint", "error", msg);
        setActionError(msg);
      } else {
        const hint = `${msg} If Fly.io already created token "${createRequest.name}", check with fly tokens list and revoke it.`;
        updateStep("mint", "error", hint);
        setActionError(hint);
      }
      setBusyState(false, null);
      return;
    }

    // Step 3: Publish updated secret and metadata atomically
    updateStep("publish", "active");
    const rotationKey = secretRotationKey(secretPath);
    const { nextRotation, expiredPrevious } = buildNextRotationState(
      syncedRotation,
      created,
      nowSeconds,
    );

    const publishQueue: QueuedChange[] = [
      {
        uid: "rot-secret",
        type: "set",
        color: "update",
        path: secretPath,
        value: created.secret_value,
      },
      {
        uid: "rot-meta",
        type: "set_metadata",
        color: "update",
        key: rotationKey,
        value: JSON.stringify(nextRotation),
      },
    ];

    let publishedVault: VaultData | null = null;
    let publishError: unknown = null;
    try {
      await publishChanges(
        token,
        syncedVault.admins_version,
        syncedVault.version,
        publishQueue,
        syncedVault.persistent_node_ids,
        extraPeers,
      );
    } catch (error) {
      publishError = error;
    }

    if (publishError !== null) {
      const publishMsg = errorMessage(publishError, "Failed to publish vault.");
      const isDefinitiveFailure =
        publishError instanceof ApiClientError &&
        publishError.status >= 400 &&
        publishError.status < 500;

      let verifiedPublished = false;
      let shouldRollback = isDefinitiveFailure;
      let checkVault: VaultData | null = null;

      if (!isDefinitiveFailure) {
        updateStep("publish", "active", "Outcome unclear — verifying with peers…");
        try {
          checkVault = await fetchVault(token, extraPeers);
          const checkRotation = parseRotationMetadata(checkVault.metadata[rotationKey]);
          const decision = classifyUnclearPublish(
            syncedVault.version,
            checkVault.version,
            checkRotation,
            created.external_id,
          );

          if (decision === "verified" && checkRotation) {
            verifiedPublished = true;
            publishedVault = checkVault;
            setActiveVault(checkVault);
            setActiveRotation(checkRotation);
            onVaultUpdated(checkVault);
          } else if (decision === "rollback") {
            // Another revision advanced the version, so our in-flight publish can never land.
            shouldRollback = true;
          } else {
            // Peers still hold syncedVault.version, so our publish could still arrive.
            // Fence it out with a metadata-only revision before revoking the new token.
            updateStep("publish", "active", "Fencing out unconfirmed publish before rollback…");
            const baseRotation = checkRotation ?? syncedRotation;
            const fencedEntry: PendingRevocation = {
              external_id: created.external_id,
              created_at: nowSeconds,
              failed_at: Math.floor(Date.now() / 1000),
              error: truncateError(publishMsg),
            };
            const fencedRotation: RotationMetadata = {
              ...baseRotation,
              pending_revocations: [...baseRotation.pending_revocations, fencedEntry],
            };

            let fencedVault: VaultData | null = null;
            try {
              fencedVault = await publishMetadataOnly(checkVault, fencedRotation);
            } catch (fenceError) {
              let recheckDetail = errorMessage(fenceError, "Fence publish failed.");
              try {
                const recheck = await fetchVault(token, extraPeers);
                const recheckRotation = parseRotationMetadata(recheck.metadata[rotationKey]);
                if (
                  recheckRotation?.current?.external_id === created.external_id ||
                  recheckRotation?.previous?.external_id === created.external_id
                ) {
                  verifiedPublished = true;
                  publishedVault = recheck;
                  setActiveVault(recheck);
                  setActiveRotation(recheckRotation);
                  onVaultUpdated(recheck);
                }
              } catch (recheckError) {
                recheckDetail = errorMessage(recheckError, recheckDetail);
              }

              if (!verifiedPublished) {
                updateStep("publish", "error", `${publishMsg} (${recheckDetail})`);
                setManualRecoveryId(created.external_id);
                setActionError(
                  `${publishMsg} Could not confirm whether token ${created.external_id} was published (${recheckDetail}). Reload the vault to verify before revoking it manually.`,
                );
                setBusyState(false, created.external_id);
                return;
              }
            }

            if (!verifiedPublished && fencedVault) {
              try {
                await revokeProviderToken(
                  token,
                  {
                    provider: syncedRotation.provider,
                    credential: syncedCredential,
                    external_id: created.external_id,
                  },
                  extraPeers,
                );
              } catch (revokeErr) {
                const revokeErrMsg = errorMessage(revokeErr, "Rollback revoke failed.");
                updateStep(
                  "publish",
                  "error",
                  `${publishMsg} Fenced publish; saved ${created.external_id} to unrevoked tokens.`,
                );
                setActionError(
                  `${publishMsg} The unconfirmed publish was fenced out, but revoking ${created.external_id} failed (${revokeErrMsg}). Retry under Unrevoked tokens.`,
                );
                setBusyState(false, null);
                return;
              }

              const latestFencedRotation = parseRotationMetadata(fencedVault.metadata[rotationKey]) ?? fencedRotation;
              const cleaned: RotationMetadata = {
                ...latestFencedRotation,
                pending_revocations: latestFencedRotation.pending_revocations.filter(
                  (entry) => entry.external_id !== created.external_id,
                ),
              };
              try {
                await publishMetadataOnly(fencedVault, cleaned);
                updateStep("publish", "error", `${publishMsg} Fenced and rolled back ${created.external_id}.`);
                setActionError(`${publishMsg} The unconfirmed publish was fenced out and the new token was revoked.`);
              } catch {
                updateStep(
                  "publish",
                  "error",
                  `${publishMsg} Fenced and revoked ${created.external_id} (dismiss pending entry after reload).`,
                );
                setActionError(
                  `${publishMsg} The unconfirmed publish was fenced out and ${created.external_id} was revoked, but clearing its pending entry failed. Reload and dismiss it under Unrevoked tokens.`,
                );
              }

              setBusyState(false, null);
              return;
            }
          }
        } catch {
          updateStep("publish", "error", publishMsg);
          setManualRecoveryId(created.external_id);
          setActionError(
            `${publishMsg} Could not verify with peers whether token ${created.external_id} was published. Reload the vault to check before revoking it manually.`,
          );
          setBusyState(false, created.external_id);
          return;
        }
      }

      if (!verifiedPublished && shouldRollback) {
        updateStep("publish", "error", `${publishMsg} Rolling back new token…`);
        try {
          await revokeProviderToken(
            token,
            {
              provider: syncedRotation.provider,
              credential: syncedCredential,
              external_id: created.external_id,
            },
            extraPeers,
          );
          updateStep("publish", "error", `${publishMsg} Rolled back new token ${created.external_id}.`);
          setActionError(`${publishMsg} The newly created token was revoked automatically.`);
          setBusyState(false, null);
          return;
        } catch (rollbackError) {
          const rollbackMsg = errorMessage(rollbackError, "Rollback revoke failed.");
          let recordedInVault = false;

          try {
            const latestVault = checkVault ?? (await fetchVault(token, extraPeers));
            const latestRotation = parseRotationMetadata(latestVault.metadata[rotationKey]);
            if (latestRotation) {
              const recordedRotation: RotationMetadata = {
                ...latestRotation,
                pending_revocations: [
                  ...latestRotation.pending_revocations,
                  {
                    external_id: created.external_id,
                    created_at: nowSeconds,
                    failed_at: Math.floor(Date.now() / 1000),
                    error: truncateError(rollbackMsg),
                  },
                ],
              };
              await publishMetadataOnly(latestVault, recordedRotation);
              recordedInVault = true;
            }
          } catch {
            recordedInVault = false;
          }

          if (recordedInVault) {
            updateStep(
              "publish",
              "error",
              `${publishMsg} Rollback failed; saved ${created.external_id} to unrevoked tokens.`,
            );
            setActionError(
              `${publishMsg} Automatic rollback failed (${rollbackMsg}). Token ${created.external_id} was recorded under Unrevoked tokens for retry.`,
            );
            setBusyState(false, null);
            return;
          }

          updateStep("publish", "error", `${publishMsg} Rollback failed: ${rollbackMsg}`);
          setManualRecoveryId(created.external_id);
          setActionError(
            `${publishMsg} Automatic rollback also failed (${rollbackMsg}). Copy and revoke token ${created.external_id} manually before closing.`,
          );
          setBusyState(false, created.external_id);
          return;
        }
      }
    }

    // Refresh vault separately so a read error never rolls back a live published token.
    if (!publishedVault) {
      try {
        try {
          publishedVault = await readActiveVault(token, syncedVault.persistent_node_ids);
        } catch {
          publishedVault = await fetchVault(token, extraPeers);
        }

        setActiveVault(publishedVault);
        setActiveRotation(nextRotation);
        onVaultUpdated(publishedVault);
      } catch (refreshError) {
        const refreshMsg = errorMessage(refreshError, "Vault reload failed.");
        updateStep("publish", "done", "Published (reload failed — refresh vault manually)");
        setCompletedVersion(syncedVault.version + 1);
        setActiveRotation(nextRotation);
        setActionError(
          `New token ${created.external_id} was published, but reloading the vault failed (${refreshMsg}). Click Reload Vault from Peers.`,
        );
        onNotify("success", `Rotated ${secretPath}. Reload vault to refresh local state.`);
        setBusyState(false, null);
        return;
      }
    }

    updateStep("publish", "done", `Published version ${publishedVault.version}`);

    // Step 4: Revoke expired previous token (already persisted in pending_revocations in Step 3)
    if (expiredPrevious) {
      updateStep("revoke", "active");
      try {
        await revokeProviderToken(
          token,
          {
            provider: syncedRotation.provider,
            credential: syncedCredential,
            external_id: expiredPrevious.external_id,
          },
          extraPeers,
        );

        const currentMeta =
          parseRotationMetadata(publishedVault.metadata[rotationKey]) ?? nextRotation;
        const clearedMeta: RotationMetadata = {
          ...currentMeta,
          pending_revocations: currentMeta.pending_revocations.filter(
            (entry) => entry.external_id !== expiredPrevious.external_id,
          ),
        };
        try {
          publishedVault = await publishMetadataOnly(publishedVault, clearedMeta);
          updateStep("revoke", "done", `Revoked ${expiredPrevious.external_id}`);
        } catch {
          updateStep(
            "revoke",
            "done",
            `Revoked ${expiredPrevious.external_id} (dismiss pending entry after reload)`,
          );
        }
      } catch (revokeError) {
        const revokeMsg = errorMessage(revokeError, "Failed to revoke expired token.");
        const currentMeta =
          parseRotationMetadata(publishedVault.metadata[rotationKey]) ?? nextRotation;
        const withError: RotationMetadata = {
          ...currentMeta,
          pending_revocations: currentMeta.pending_revocations.map((entry) => {
            if (entry.external_id !== expiredPrevious.external_id) {
              return entry;
            }

            return {
              ...entry,
              failed_at: Math.floor(Date.now() / 1000),
              error: truncateError(revokeMsg),
            };
          }),
        };

        try {
          publishedVault = await publishMetadataOnly(publishedVault, withError);
          updateStep("revoke", "error", `Saved to unrevoked tokens: ${revokeMsg}`);
        } catch {
          updateStep(
            "revoke",
            "error",
            `Revoke failed (token still listed under unrevoked tokens): ${revokeMsg}`,
          );
        }
      }
    }

    setCompletedVersion(publishedVault.version);
    onNotify("success", `Rotated ${secretPath} (version ${publishedVault.version}).`);
    setBusyState(false, null);
  }

  async function handleRevokePreviousNow() {
    if (running) {
      return;
    }

    setBusyState(true);
    setActionError(null);
    try {
      const { syncedVault, syncedRotation, syncedCredential } = await syncLatestRotation();
      if (!syncedRotation.previous) {
        onNotify("success", "Previous token was already revoked.");
        setBusyState(false);
        return;
      }

      if (!syncedCredential) {
        throw new Error(`Maintenance credential ${syncedRotation.credential_path} is missing.`);
      }

      const previousId = syncedRotation.previous.external_id;
      await revokeProviderToken(
        token,
        {
          provider: syncedRotation.provider,
          credential: syncedCredential,
          external_id: previousId,
        },
        extraPeers,
      );

      const cleared: RotationMetadata = {
        ...syncedRotation,
        previous: null,
      };
      await publishMetadataOnly(syncedVault, cleared);
      onNotify("success", `Revoked previous token ${previousId}.`);
    } catch (error) {
      setActionError(errorMessage(error, "Failed to revoke previous token."));
    } finally {
      setBusyState(false);
    }
  }

  async function handleRetryPendingRevocation(item: PendingRevocation) {
    if (running) {
      return;
    }

    setBusyState(true);
    setActionError(null);
    try {
      const { syncedVault, syncedRotation, syncedCredential } = await syncLatestRotation();
      if (!syncedCredential) {
        throw new Error(`Maintenance credential ${syncedRotation.credential_path} is missing.`);
      }

      await revokeProviderToken(
        token,
        {
          provider: syncedRotation.provider,
          credential: syncedCredential,
          external_id: item.external_id,
        },
        extraPeers,
      );

      const next: RotationMetadata = {
        ...syncedRotation,
        pending_revocations: syncedRotation.pending_revocations.filter(
          (entry) => entry.external_id !== item.external_id,
        ),
      };
      await publishMetadataOnly(syncedVault, next);
      onNotify("success", `Revoked unrevoked token ${item.external_id}.`);
    } catch (error) {
      setActionError(errorMessage(error, "Retry revocation failed."));
    } finally {
      setBusyState(false);
    }
  }

  async function handleDismissPendingRevocation(item: PendingRevocation) {
    if (running) {
      return;
    }

    setBusyState(true);
    setActionError(null);
    try {
      const { syncedVault, syncedRotation } = await syncLatestRotation();
      const next: RotationMetadata = {
        ...syncedRotation,
        pending_revocations: syncedRotation.pending_revocations.filter(
          (entry) => entry.external_id !== item.external_id,
        ),
      };
      await publishMetadataOnly(syncedVault, next);
      onNotify("success", `Dismissed ${item.external_id} from pending revocations.`);
    } catch (error) {
      setActionError(errorMessage(error, "Failed to dismiss pending revocation."));
    } finally {
      setBusyState(false);
    }
  }

  function handleSafeClose() {
    setManualRecoveryId(null);
    onLockCloseChange(false);
    onClose();
  }

  let closeLabel = "Cancel";
  if (manualRecoveryId) {
    closeLabel = "I copied this ID — Close";
  } else if (completedVersion !== null) {
    closeLabel = "Done";
  }

  return (
    <div className="rotation-modal">
      <p className="hint">
        Secret: <code>{secretPath}</code>
      </p>

      <div className="rotation-summary">
        <div className="rotation-summary-row">
          <span className="muted">Provider</span>
          <strong>{providerLabel(activeRotation.provider)}</strong>
        </div>
        <div className="rotation-summary-row">
          <span className="muted">Target app</span>
          <code>{activeRotation.config.app}</code>
        </div>
        <div className="rotation-summary-row">
          <span className="muted">Maintenance token</span>
          <code>{activeRotation.credential_path}</code>
        </div>
        {activeRotation.current && (
          <div className="rotation-summary-row">
            <span className="muted">Current token ID</span>
            <span>
              <code>{activeRotation.current.external_id}</code>{" "}
              <span className="muted">({formatTimestamp(activeRotation.current.created_at)})</span>
            </span>
          </div>
        )}
        {activeRotation.previous && (
          <div className="rotation-summary-row">
            <span className="muted">Previous token (alive)</span>
            <span>
              <code>{activeRotation.previous.external_id}</code>{" "}
              <span className="muted">({formatTimestamp(activeRotation.previous.created_at)})</span>
            </span>
          </div>
        )}
      </div>

      {queueLength > 0 && (
        <div className="access-warning" role="alert">
          Publish or clear your {queueLength} queued{" "}
          {queueLength === 1 ? "change" : "changes"} before rotating so rotation publishes cleanly.
        </div>
      )}

      {!hasCredential && (
        <div className="access-warning" role="alert">
          Maintenance credential <code>{activeRotation.credential_path}</code> was not found in this vault.
          Create it first before rotating.
        </div>
      )}

      {hasCredential && credentialExposedToNonAdmin && (
        <div className="access-warning" role="alert">
          Maintenance credential <code>{activeRotation.credential_path}</code> is currently readable by non-admin members.
          Restrict access to admins only before rotating.
        </div>
      )}

      <ol className="rotation-steps">
        {steps.map((step) => (
          <li key={step.id} className={`rotation-step step-${step.status}`}>
            <span className="rotation-step-dot" aria-hidden="true" />
            <div className="rotation-step-body">
              <strong>{step.label}</strong>
              {step.detail && <span className="muted">{step.detail}</span>}
            </div>
          </li>
        ))}
      </ol>

      {actionError && (
        <div className="access-warning" role="alert">
          {actionError}
        </div>
      )}

      {manualRecoveryId && (
        <div className="rotation-recovery">
          <span className="hint">Manual cleanup command (copy before closing):</span>
          <div className="input-with-action">
            <input readOnly value={manualRevokeCommand(activeRotation, manualRecoveryId)} />
            <button
              type="button"
              className="small-btn"
              onClick={() =>
                onCopy("Revoke command", manualRevokeCommand(activeRotation, manualRecoveryId))
              }
            >
              Copy
            </button>
          </div>
        </div>
      )}

      {completedVersion !== null && (
        <div className="rotation-complete">
          <strong>Published version {completedVersion}.</strong>
          {activeRotation.previous ? (
            <p className="hint">
              Previous token <code>{activeRotation.previous.external_id}</code> stays active so running workers can pick up the new vault without interruption.
              Revoke it now once deploys are on the new version, or leave it until the next rotation.
            </p>
          ) : (
            <p className="hint">New token is live in the vault.</p>
          )}
        </div>
      )}

      {activeRotation.pending_revocations.length > 0 && (
        <div className="rotation-orphans">
          <span className="access-preview-title">
            Unrevoked tokens ({activeRotation.pending_revocations.length})
          </span>
          {activeRotation.pending_revocations.map((item) => (
            <div key={item.external_id} className="rotation-orphan-row">
              <div className="metadata-check-text">
                <code>{item.external_id}</code>
                <span className="metadata-check-value">{item.error}</span>
              </div>
              <div className="actions">
                <button
                  type="button"
                  className="small-btn"
                  disabled={running || !hasCredential}
                  onClick={() => void handleRetryPendingRevocation(item)}
                >
                  Retry
                </button>
                <button
                  type="button"
                  className="small-btn"
                  disabled={running}
                  onClick={() =>
                    onCopy("Revoke command", manualRevokeCommand(activeRotation, item.external_id))
                  }
                >
                  Copy CLI
                </button>
                <button
                  type="button"
                  className="small-btn"
                  disabled={running}
                  onClick={() => void handleDismissPendingRevocation(item)}
                >
                  Dismiss
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      <div className="modal-actions">
        {activeRotation.previous && (
          <button
            type="button"
            disabled={running || !hasCredential}
            onClick={() => void handleRevokePreviousNow()}
          >
            Revoke Previous Now
          </button>
        )}
        <button type="button" disabled={running} onClick={handleSafeClose}>
          {closeLabel}
        </button>
        {completedVersion === null && !manualRecoveryId && (
          <button
            type="button"
            className="primary"
            disabled={!canStartRotation}
            onClick={() => void handleStartRotation()}
          >
            {running ? "Rotating…" : "Rotate & Publish"}
          </button>
        )}
      </div>
    </div>
  );
}
