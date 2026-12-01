import { expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import Form from "../components/remote/RemoteHostForm.vue";
import { emptyForm, buildSavePayload } from "../remoteHosts";
it.each([
  ["ssh://deploy@server:2222", "server", "deploy", "2222", true],
  ["ssh://me@[::1]:2200", "::1", "me", "2200", true],
  ["server:65536", "server:65536", "", "", false],
])("host blur and submission, %s", async (input, host, user, port, ok) => {
  const w = mount(Form, {
    props: { initial: emptyForm() },
    attachTo: document.body,
  });
  try {
    const h = w.get("#ssh-target-host");
    await h.setValue(input);
    await h.trigger("blur");
    expect(h.element.value).toBe(host);
    expect(w.get("#ssh-target-username").element.value).toBe(user);
    if (ok) expect(w.get("#ssh-target-port").element.value).toBe(port);
    await w.get("form").trigger("submit");
    const payload = buildSavePayload(w.emitted("save")[0][0]);
    expect(payload.ok).toBe(ok);
    if (ok)
      expect(payload.target).toMatchObject({
        host,
        username: user,
        port: Number(port),
      });
    else expect(payload.error).toMatch(/port/i);
  } finally {
    w.unmount();
  }
});

it("keeps an edited draft on backdrop press and closes after the edit is reverted", async () => {
  const w = mount(Form, { props: { initial: emptyForm() }, attachTo: document.body });
  try {
    const host = w.get("#ssh-target-host");
    await host.setValue("lab");
    await w.get(".rh-backdrop").trigger("pointerdown");
    expect(w.emitted("close")).toBeUndefined();
    expect(host.element.value).toBe("lab");
    await host.setValue("");
    const buttons = w.findAll("button").filter(b => !b.element.disabled);
    buttons[0].element.focus();
    await buttons[0].trigger("keydown", { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(buttons.at(-1).element);
    await buttons.at(-1).trigger("keydown", { key: "Tab" });
    expect(document.activeElement).toBe(buttons[0].element);
    await w.get(".rh-backdrop").trigger("pointerdown");
    expect(w.emitted("close")).toHaveLength(1);
  } finally {
    w.unmount();
  }
});
