// Shows the chosen sample link the way LinkRouter would.
const box = document.getElementById("address");
const samples = document.querySelectorAll(".samples button");
for (const sample of samples) {
  sample.addEventListener("click", () => {
    for (const other of samples) other.setAttribute("aria-pressed", String(other === sample));
    for (const part of box.querySelectorAll("[data-part]")) {
      part.textContent = sample.dataset[part.dataset.part];
    }
    box.className = `address ${sample.dataset.level}`;
  });
}
