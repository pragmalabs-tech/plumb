// Plain custom elements. No build step: designs open straight from disk.
const css = (s) => { const t = document.createElement("style"); t.textContent = s; return t; };
const TONE = { success: "var(--sf-green-600)", error: "var(--sf-orange-700)", info: "var(--sf-blue-600)" };

class SfInput extends HTMLElement {
  connectedCallback() {
    const tone = this.getAttribute("tone");
    const root = this.attachShadow({ mode: "open" });
    root.append(css(`input{height:36px;box-sizing:border-box;padding:0 10px;font:inherit;font-size:14px;border-radius:var(--sf-radius-8);border:1px solid ${TONE[tone] || "var(--sf-gray-300)"};min-width:200px}`));
    const i = document.createElement("input");
    i.placeholder = this.getAttribute("placeholder") || "";
    i.value = this.getAttribute("value") || "";
    i.disabled = this.hasAttribute("disabled");
    if (tone === "error") i.setAttribute("aria-invalid", "true");
    root.append(i);
  }
}
class SfButton extends HTMLElement {
  connectedCallback() {
    const secondary = this.getAttribute("variant") === "secondary";
    const root = this.attachShadow({ mode: "open" });
    root.append(css(`button{height:36px;padding:0 14px;font:inherit;font-size:14px;border-radius:var(--sf-radius-8);border:1px solid ${secondary ? "var(--sf-gray-300)" : "var(--sf-blue-600)"};background:${secondary ? "#fff" : "var(--sf-blue-600)"};color:${secondary ? "var(--sf-gray-900)" : "#fff"}}`));
    const b = document.createElement("button");
    b.textContent = this.hasAttribute("loading") ? "…" : this.textContent;
    b.disabled = this.hasAttribute("loading");
    root.append(b);
  }
}
class SfMessage extends HTMLElement {
  connectedCallback() {
    const tone = this.getAttribute("tone") || "info";
    this.setAttribute("role", tone === "error" ? "alert" : "status");
    this.style.cssText = `display:block;width:100%;font-size:13px;color:${TONE[tone]}`;
  }
}
customElements.define("sf-input", SfInput);
customElements.define("sf-button", SfButton);
customElements.define("sf-message", SfMessage);
