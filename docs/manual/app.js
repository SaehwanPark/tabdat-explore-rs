function toggleTheme() {
  const root = document.documentElement;
  const next = root.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
  root.setAttribute('data-theme', next);
  localStorage.setItem('tabdat-theme', next);
}
(function initTheme() {
  const saved = localStorage.getItem('tabdat-theme');
  if (saved) document.documentElement.setAttribute('data-theme', saved);
})();

function toggleSidebar() {
  document.getElementById('sidebar').classList.toggle('open');
}

function copyCode(btn) {
  const code = btn.nextElementSibling.innerText;
  navigator.clipboard.writeText(code).then(() => {
    btn.textContent = 'Copied!';
    setTimeout(() => { btn.textContent = 'Copy'; }, 1400);
  });
}

function filterDocs(q) {
  const query = q.trim().toLowerCase();
  const cards = document.querySelectorAll('.cmd-card');
  const groups = document.querySelectorAll('.cmd-group');
  const sections = document.querySelectorAll('.manual-section:not(#command-reference)');

  if (!query) {
    cards.forEach(c => c.classList.remove('hidden'));
    groups.forEach(g => g.classList.remove('hidden'));
    sections.forEach(s => s.classList.remove('hidden'));
    return;
  }

  sections.forEach(s => {
    const match = s.innerText.toLowerCase().includes(query);
    s.classList.toggle('hidden', !match);
  });

  groups.forEach(g => {
    let anyVisible = false;
    g.querySelectorAll('.cmd-card').forEach(c => {
      const name = c.dataset.cmd.toLowerCase();
      const text = c.innerText.toLowerCase();
      const match = name.includes(query) || text.includes(query);
      c.classList.toggle('hidden', !match);
      if (match) anyVisible = true;
    });
    g.classList.toggle('hidden', !anyVisible);
  });
}
