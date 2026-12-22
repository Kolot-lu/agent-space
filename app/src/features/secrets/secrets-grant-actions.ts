import {
  allowSecretOnce,
  approveChange,
  denySecretGrant,
  errorMessage,
  rejectChange,
  type DaemonClient,
} from "../../api";
import type { ProjectId } from "../../generated";
import type { SecretGrantRequest } from "./secrets-controller";

type GrantSink = {
  readonly setResult: (text: string) => void;
  readonly setError: (text: string) => void;
  readonly reload: () => Promise<void>;
};

/** Allow once, grant to role, and deny for a pending secret request. */
export function createSecretGrantActions(
  client: DaemonClient,
  project: ProjectId,
  sink: GrantSink,
) {
  return {
    allowOnce: async (request: SecretGrantRequest) => {
      if (request.agentId == null) {
        return;
      }
      try {
        await allowSecretOnce(client, project, request.agentId, request.secret);
        await rejectChange(client, project, request.changesetId);
        sink.setResult(`Allowed once: ${request.name}.`);
        await sink.reload();
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
    grantRole: async (request: SecretGrantRequest) => {
      try {
        await approveChange(
          client,
          project,
          request.changesetId,
          request.index,
        );
        sink.setResult(
          `Granted ${request.name} to role ${request.agentRole}.`,
        );
        await sink.reload();
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
    deny: async (request: SecretGrantRequest) => {
      try {
        await denySecretGrant(
          client,
          project,
          request.secret,
          request.agentId ?? undefined,
        );
        await rejectChange(client, project, request.changesetId);
        sink.setResult(
          `Denied. ${request.agentName} was told the secret is not available.`,
        );
        await sink.reload();
      } catch (caught) {
        sink.setError(errorMessage(caught));
      }
    },
  };
}
