import { cleanup, signal } from "nsh";
import { errorMessage, type RemoteAccessApi } from "../../../api";
import type {
  DevicePermission,
  PairedClientDto,
  PairingCodeDto,
  RemoteAuditDto,
} from "../../../generated";
import { runGuardedLoad } from "../guarded-load";

const AUDIT_PAGE = 20;
const AUDIT_MAX = 500;

export type AccessController = {
  readonly clients: () => readonly PairedClientDto[];
  readonly audit: () => readonly RemoteAuditDto[];
  readonly hasMoreAudit: () => boolean;
  readonly loading: () => boolean;
  readonly error: () => string | null;
  readonly code: () => PairingCodeDto | null;
  readonly permission: () => DevicePermission;
  readonly name: () => string;
  readonly creating: () => boolean;
  readonly codeError: () => string | null;
  /** Clock used by the countdown. */
  readonly now: () => number;
  readonly revoking: () => PairedClientDto | null;
  readonly revokeError: () => string | null;
  readonly setPermission: (permission: DevicePermission) => void;
  readonly setName: (name: string) => void;
  readonly createCode: () => Promise<void>;
  readonly askRevoke: (client: PairedClientDto | null) => void;
  readonly confirmRevoke: () => Promise<void>;
  readonly moreAudit: () => Promise<void>;
  readonly reload: () => Promise<void>;
};

/** State of the "access to this device" section. `nowMs` freezes the clock for tests. */
export function createAccessController(
  api: RemoteAccessApi,
  nowMs?: number,
): AccessController {
  const clients = signal<PairedClientDto[]>([]);
  const audit = signal<RemoteAuditDto[]>([]);
  const limit = signal(AUDIT_PAGE);
  const loading = signal(true);
  const error = signal<string | null>(null);
  const code = signal<PairingCodeDto | null>(null);
  const permission = signal<DevicePermission>("full");
  const name = signal("");
  const creating = signal(false);
  const codeError = signal<string | null>(null);
  const now = signal(nowMs ?? Date.now());
  const revoking = signal<PairedClientDto | null>(null);
  const revokeError = signal<string | null>(null);
  let alive = true;

  if (nowMs == null) {
    const timer = setInterval(() => now.set(Date.now()), 1000);
    cleanup(() => clearInterval(timer));
  }
  cleanup(() => {
    alive = false;
  });

  const reload = (): Promise<void> =>
    runGuardedLoad({ alive: () => alive, loading, error }, async () => {
      const [list, entries] = await Promise.all([
        api.listPairedClients(),
        api.listRemoteAudit(limit()),
      ]);
      if (alive) {
        clients.set(list);
        audit.set(entries);
      }
    });
  void reload();

  return {
    clients,
    audit,
    hasMoreAudit: () => audit().length >= limit() && limit() < AUDIT_MAX,
    loading,
    error,
    code,
    permission,
    name,
    creating,
    codeError,
    now,
    revoking,
    revokeError,
    setPermission: permission.set,
    setName: name.set,
    reload,
    createCode: async () => {
      creating.set(true);
      codeError.set(null);
      try {
        code.set(await api.createPairingCode(permission(), name().trim() || undefined));
        now.set(nowMs ?? Date.now());
      } catch (caught) {
        codeError.set(errorMessage(caught));
      } finally {
        creating.set(false);
      }
    },
    askRevoke: (client) => {
      revokeError.set(null);
      revoking.set(client);
    },
    confirmRevoke: async () => {
      const target = revoking();
      if (target == null) {
        return;
      }
      try {
        await api.revokeClient(target.key);
        revoking.set(null);
        await reload();
      } catch (caught) {
        revokeError.set(errorMessage(caught));
      }
    },
    moreAudit: async () => {
      limit.set(Math.min(AUDIT_MAX, limit() + AUDIT_PAGE));
      await reload();
    },
  };
}
