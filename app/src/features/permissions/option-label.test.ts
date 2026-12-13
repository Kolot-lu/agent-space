import { expect, test } from "nsh/test";
import type { PermissionOption } from "../../generated";
import { permissionOptionView, sortPermissionOptions } from "./option-label";

test("permissionOptionView maps kinds to design labels and keeps option id", () => {
  const option: PermissionOption = {
    id: "opt-allow-1",
    label: "server label",
    kind: "allow_once",
  };
  const view = permissionOptionView(option);
  expect(view.id).toBe("opt-allow-1");
  expect(view.label).toBe("Allow once");
  expect(view.variant).toBe("primary");
});

test("sortPermissionOptions orders allow then deny", () => {
  const options: PermissionOption[] = [
    { id: "d", label: "Deny", kind: "reject_once" },
    { id: "a", label: "Always", kind: "allow_always" },
    { id: "o", label: "Once", kind: "allow_once" },
  ];
  expect(sortPermissionOptions(options).map((o) => o.id)).toEqual([
    "o",
    "a",
    "d",
  ]);
});
