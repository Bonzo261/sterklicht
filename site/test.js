// Het meldformulier op de testpagina. Er gaat niets naar een server van ons: de
// tester deelt de melding zelf, of opent hem ingevuld op GitHub.
(() => {
  const form = document.getElementById("melding"), el = (id) => document.getElementById("t-" + id);
  const BEWAAR = ["computer", "apparatuur"], VELDEN = ["gedaan", "gebeurde", "versie", "computer", "apparatuur"];
  const status = el("status"), tekst = el("tekst"), waarde = (id) => el(id).value.trim();
  try { for (const id of BEWAAR) el(id).value = localStorage.getItem("sterklicht-test-" + id) || ""; } catch { /* zonder opslag begint het leeg */ }

  const bericht = () => [
    `${form.dataset.kop}: ${waarde("kort")}`,
    `${waarde("soort")} (${waarde("onderdeel")})`,
    ...VELDEN.filter(waarde).map((id) => `${form.querySelector(`label[for=t-${id}]`).textContent}\n${waarde(id)}`),
  ].join("\n\n");

  /** Het formulier op GitHub, met alles al ingevuld. De namen zijn de id's in .github/ISSUE_TEMPLATE. */
  const github = () => {
    const url = new URL(form.dataset.github);
    url.searchParams.set("title", `Test: ${waarde("kort")}`);
    url.searchParams.set("onderwerp", `${waarde("soort")} (${waarde("onderdeel")})`);
    for (const id of VELDEN) if (waarde(id)) url.searchParams.set(id, waarde(id));
    return url.href;
  };

  async function deel(text) {
    // Alleen op een telefoon of tablet: daar staan de apps om naar te delen.
    if (navigator.share && matchMedia("(pointer: coarse)").matches) {
      try { await navigator.share({ text }); return form.dataset.gedeeld; }
      catch (e) { if (e.name === "AbortError") return ""; /* delen mag niet: dan kopiëren */ }
    }
    try { await navigator.clipboard.writeText(text); return form.dataset.gekopieerd; }
    catch { return form.dataset.zelf; }
  }

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    try { for (const id of BEWAAR) localStorage.setItem("sterklicht-test-" + id, waarde(id)); } catch { /* dan niet bewaren */ }
    if (e.submitter && e.submitter.value === "github") {
      const a = Object.assign(document.createElement("a"), { href: github(), target: "_blank", rel: "noopener" });
      document.body.append(a); a.click(); a.remove();
      return;
    }
    tekst.value = bericht(); tekst.hidden = false;
    status.textContent = "";
    status.textContent = await deel(tekst.value);
  });
})();
