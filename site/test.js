// Het meldformulier op de testpagina. Versturen mailt de melding via Web3Forms;
// de sleutel in data-sleutel is openbaar en hoort bij het mailadres van de maker.
// Een tester kan de melding ook zelf delen, of ingevuld openen op GitHub.
(() => {
  const form = document.getElementById("melding"), el = (id) => document.getElementById("t-" + id);
  const BEWAAR = ["computer", "apparatuur", "naam"], VELDEN = ["gedaan", "gebeurde", "versie", "computer", "apparatuur"];
  const status = el("status"), tekst = el("tekst"), waarde = (id) => el(id).value.trim();
  try { for (const id of BEWAAR) el(id).value = localStorage.getItem("sterklicht-test-" + id) || ""; } catch { /* zonder opslag begint het leeg */ }

  const bericht = () => [
    `${form.dataset.kop}: ${waarde("kort")}`,
    `${waarde("soort")} (${waarde("onderdeel")})`,
    ...[...VELDEN, "naam"].filter(waarde).map((id) => `${form.querySelector(`label[for=t-${id}]`).textContent}\n${waarde(id)}`),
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

  /** Mailt de melding. Geeft terug of dat is gelukt. */
  async function mail(message) {
    const adres = /[^\s@<>,;()]+@[^\s@<>,;()]+\.[^\s@<>,;()]+/.exec(waarde("naam"));
    try {
      const r = await fetch("https://api.web3forms.com/submit", {
        method: "POST", headers: { "Content-Type": "application/json", Accept: "application/json" },
        body: JSON.stringify({
          access_key: form.dataset.sleutel, subject: `${form.dataset.kop}: ${waarde("kort")}`, from_name: form.dataset.kop,
          message, botcheck: el("botcheck").checked, ...(adres && { replyto: adres[0] }),
        }),
      });
      return r.ok && (await r.json()).success === true;
    } catch { return false; }
  }

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    try { for (const id of BEWAAR) localStorage.setItem("sterklicht-test-" + id, waarde(id)); } catch { /* dan niet bewaren */ }
    if (e.submitter && e.submitter.value === "github") {
      const a = Object.assign(document.createElement("a"), { href: github(), target: "_blank", rel: "noopener" });
      document.body.append(a); a.click(); a.remove();
      return;
    }
    if (e.submitter && e.submitter.value === "delen") {
      tekst.value = bericht(); tekst.hidden = false;
      status.textContent = "";
      status.textContent = await deel(tekst.value);
      return;
    }
    const knop = form.querySelector("button[value=mail]");
    knop.disabled = true; tekst.hidden = true;
    status.textContent = form.dataset.bezig;
    const gelukt = await mail(bericht());
    knop.disabled = false;
    status.textContent = gelukt ? form.dataset.verstuurd : form.dataset.mislukt;
    if (gelukt) for (const id of ["kort", "gedaan", "gebeurde"]) el(id).value = "";
  });
})();
