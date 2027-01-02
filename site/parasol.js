// mdBook has no place for a link of one's own in its top bar.
const support = document.createElement("a");
support.className = "support-link";
support.href = `${path_to_root}index.html#support`;
support.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path fill="currentColor" d="M12 21C5 16.5 2 12.6 2 8.9 2 6 4.2 4 6.9 4c2 0 3.6 1.1 5.1 3 1.5-1.9 3.1-3 5.1-3C19.8 4 22 6 22 8.9c0 3.7-3 7.6-10 12.1z"/></svg> Support';
document.querySelector(".right-buttons").prepend(support);
