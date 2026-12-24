(() => {
  "use strict";

  const root = document.documentElement;
  const body = document.body;
  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  /* ----- header state + scroll progress ---------------------------------- */

  const header = document.querySelector(".site-header");
  const progress = document.querySelector(".scroll-progress");

  const onScroll = () => {
    const y = window.scrollY || window.pageYOffset || 0;
    if (header) header.classList.toggle("is-scrolled", y > 24);
    if (progress) {
      const max = root.scrollHeight - window.innerHeight;
      const ratio = max > 0 ? Math.min(Math.max(y / max, 0), 1) : 0;
      progress.style.transform = `scaleX(${ratio.toFixed(4)})`;
    }
  };

  window.addEventListener("scroll", onScroll, { passive: true });
  window.addEventListener("resize", onScroll);
  onScroll();

  /* ----- mobile navigation ------------------------------------------------ */

  const toggle = document.querySelector(".nav-toggle");
  const navLinks = document.getElementById("primary-nav");

  if (toggle && navLinks) {
    const setOpen = (open) => {
      body.classList.toggle("nav-open", open);
      toggle.setAttribute("aria-expanded", String(open));
    };

    toggle.addEventListener("click", () => {
      setOpen(!body.classList.contains("nav-open"));
    });

    navLinks.querySelectorAll("a").forEach((link) => {
      link.addEventListener("click", () => setOpen(false));
    });

    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && body.classList.contains("nav-open")) {
        setOpen(false);
        toggle.focus();
      }
    });

    document.addEventListener("click", (event) => {
      if (!body.classList.contains("nav-open")) return;
      if (event.target instanceof Element && event.target.closest(".site-header")) return;
      setOpen(false);
    });

    window.addEventListener("resize", () => {
      if (window.innerWidth > 1040 && body.classList.contains("nav-open")) setOpen(false);
    });
  }

  /* ----- starfield canvas -------------------------------------------------- */

  const canvas = document.getElementById("stars");
  if (canvas && canvas.getContext) {
    const ctx = canvas.getContext("2d");
    let width = 0;
    let height = 0;
    let stars = [];
    let raf = 0;
    let resizeTimer = 0;

    const palette = ["226,238,255", "127,227,245", "232,204,150"];

    const buildStars = () => {
      const count = Math.min(170, Math.max(56, Math.round((width * height) / 13000)));
      stars = Array.from({ length: count }, () => ({
        x: Math.random() * width,
        y: Math.random() * height,
        r: Math.random() * 1.25 + 0.3,
        a: Math.random() * 0.5 + 0.14,
        tw: Math.random() * Math.PI * 2,
        twSpeed: Math.random() * 0.012 + 0.003,
        drift: Math.random() * 0.035 + 0.006,
        bright: Math.random() < 0.12,
        color: palette[Math.floor(Math.random() * palette.length)],
      }));
    };

    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      width = window.innerWidth;
      height = window.innerHeight;
      canvas.width = Math.max(1, Math.floor(width * dpr));
      canvas.height = Math.max(1, Math.floor(height * dpr));
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      buildStars();
    };

    const draw = (animate) => {
      ctx.clearRect(0, 0, width, height);
      for (const star of stars) {
        if (animate) {
          star.tw += star.twSpeed;
          star.y -= star.drift;
          if (star.y < -3) {
            star.y = height + 3;
            star.x = Math.random() * width;
          }
        }
        const twinkle = 0.56 + 0.44 * Math.sin(star.tw);
        const alpha = Math.min(0.9, star.a * twinkle + (star.bright ? 0.18 : 0));
        ctx.beginPath();
        ctx.arc(star.x, star.y, star.r, 0, Math.PI * 2);
        ctx.fillStyle = `rgba(${star.color},${alpha.toFixed(3)})`;
        ctx.fill();
        if (star.bright) {
          ctx.beginPath();
          ctx.arc(star.x, star.y, star.r * 2.8, 0, Math.PI * 2);
          ctx.fillStyle = `rgba(${star.color},${(alpha * 0.14).toFixed(3)})`;
          ctx.fill();
        }
      }
    };

    const loop = () => {
      draw(true);
      raf = window.requestAnimationFrame(loop);
    };

    const start = () => {
      window.cancelAnimationFrame(raf);
      raf = 0;
      resize();
      if (reduceMotion.matches) {
        draw(false);
      } else {
        raf = window.requestAnimationFrame(loop);
      }
    };

    start();

    window.addEventListener("resize", () => {
      window.clearTimeout(resizeTimer);
      resizeTimer = window.setTimeout(start, 140);
    });

    document.addEventListener("visibilitychange", () => {
      if (document.hidden) {
        window.cancelAnimationFrame(raf);
        raf = 0;
      } else if (!raf && !reduceMotion.matches) {
        raf = window.requestAnimationFrame(loop);
      }
    });

    const onMotionChange = () => {
      window.cancelAnimationFrame(raf);
      raf = 0;
      if (reduceMotion.matches) draw(false);
      else raf = window.requestAnimationFrame(loop);
    };

    if (typeof reduceMotion.addEventListener === "function") {
      reduceMotion.addEventListener("change", onMotionChange);
    } else if (typeof reduceMotion.addListener === "function") {
      reduceMotion.addListener(onMotionChange);
    }
  }

  /* ----- reveal on scroll -------------------------------------------------- */

  const revealEls = Array.from(document.querySelectorAll(".reveal"));

  if (revealEls.length) {
    if (!("IntersectionObserver" in window) || reduceMotion.matches) {
      revealEls.forEach((el) => el.classList.add("is-visible"));
    } else {
      const revealObserver = new IntersectionObserver(
        (entries) => {
          entries.forEach((entry) => {
            if (entry.isIntersecting) {
              entry.target.classList.add("is-visible");
              revealObserver.unobserve(entry.target);
            }
          });
        },
        { threshold: 0.1, rootMargin: "0px 0px -6% 0px" }
      );
      revealEls.forEach((el) => revealObserver.observe(el));
    }
  }

  /* ----- pointer glow on feature cards ------------------------------------- */

  if (window.matchMedia("(hover: hover)").matches) {
    document.querySelectorAll(".feature").forEach((card) => {
      card.addEventListener("pointermove", (event) => {
        const rect = card.getBoundingClientRect();
        card.style.setProperty("--mx", `${(event.clientX - rect.left).toFixed(1)}px`);
        card.style.setProperty("--my", `${(event.clientY - rect.top).toFixed(1)}px`);
      });
    });
  }

  /* ----- copy-to-clipboard ------------------------------------------------- */

  const copyText = async (text) => {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return;
    }
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.top = "-1000px";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(area);
    if (!ok) throw new Error("copy failed");
  };

  document.querySelectorAll(".copy-btn").forEach((button) => {
    const block = button.closest(".code");
    const source = block ? block.querySelector("pre code") : null;
    const label = button.querySelector(".copy-label");
    const originalLabel = label ? label.textContent : "Copy";
    let resetTimer = 0;

    if (!source) return;

    button.addEventListener("click", async () => {
      const text = (source.textContent || "")
        .replace(/^\s*\$\s?/gm, "")
        .replace(/\s+$/g, "");
      try {
        await copyText(text);
        button.classList.add("is-copied");
        if (label) label.textContent = "Copied";
      } catch {
        button.classList.remove("is-copied");
        if (label) label.textContent = "Press Ctrl+C";
      }
      window.clearTimeout(resetTimer);
      resetTimer = window.setTimeout(() => {
        button.classList.remove("is-copied");
        if (label) label.textContent = originalLabel;
      }, 1900);
    });
  });

  /* ----- gallery lightbox -------------------------------------------------- */

  const shots = Array.from(document.querySelectorAll(".shot"));
  const lightbox = document.getElementById("lightbox");

  if (shots.length && lightbox) {
    const lbImg = lightbox.querySelector(".lightbox-img");
    const lbTitle = lightbox.querySelector(".lightbox-title");
    const lbDesc = lightbox.querySelector(".lightbox-desc");
    const lbCount = lightbox.querySelector(".lightbox-count");
    const lbClose = lightbox.querySelector(".lightbox-close");
    const lbPrev = lightbox.querySelector(".lightbox-prev");
    const lbNext = lightbox.querySelector(".lightbox-next");
    let current = 0;
    let lastFocused = null;

    const pad = (n) => String(n).padStart(2, "0");

    const render = (index) => {
      current = (index + shots.length) % shots.length;
      const shot = shots[current];
      const img = shot.querySelector("img");
      if (!img || !lbImg) return;
      lbImg.src = shot.dataset.full || img.currentSrc || img.src;
      lbImg.alt = img.alt || "";
      if (lbTitle) lbTitle.textContent = shot.dataset.title || "";
      if (lbDesc) lbDesc.textContent = shot.dataset.desc || "";
      if (lbCount) lbCount.textContent = `${pad(current + 1)} / ${pad(shots.length)}`;
    };

    const open = (index) => {
      lastFocused = document.activeElement;
      render(index);
      lightbox.classList.add("is-open");
      lightbox.setAttribute("aria-hidden", "false");
      body.classList.add("lightbox-open");
      if (lbClose) lbClose.focus();
    };

    const close = () => {
      lightbox.classList.remove("is-open");
      lightbox.setAttribute("aria-hidden", "true");
      body.classList.remove("lightbox-open");
      if (lastFocused instanceof HTMLElement) lastFocused.focus();
    };

    shots.forEach((shot, index) => {
      shot.addEventListener("click", () => open(index));
    });

    if (lbClose) lbClose.addEventListener("click", close);
    if (lbPrev) lbPrev.addEventListener("click", () => render(current - 1));
    if (lbNext) lbNext.addEventListener("click", () => render(current + 1));

    lightbox.addEventListener("click", (event) => {
      if (event.target === lightbox) close();
    });

    document.addEventListener("keydown", (event) => {
      if (!lightbox.classList.contains("is-open")) return;

      if (event.key === "Escape") {
        close();
      } else if (event.key === "ArrowLeft") {
        render(current - 1);
      } else if (event.key === "ArrowRight") {
        render(current + 1);
      } else if (event.key === "Tab") {
        const focusables = Array.from(lightbox.querySelectorAll("button")).filter(
          (el) => el.offsetParent !== null
        );
        if (!focusables.length) return;
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    });
  }

  /* ----- FAQ expand / collapse --------------------------------------------- */

  document.querySelectorAll("[data-accordion-toggle]").forEach((control) => {
    const scope = document.querySelector(control.dataset.accordionToggle || "");
    if (!scope) return;
    const items = Array.from(scope.querySelectorAll("details"));
    const shouldOpen = control.dataset.action === "expand";

    control.addEventListener("click", () => {
      items.forEach((item) => {
        item.open = shouldOpen;
      });
    });
  });

  /* ----- docs table of contents scroll-spy --------------------------------- */

  const tocLinks = Array.from(document.querySelectorAll(".docs-toc a[href^='#']"));

  if (tocLinks.length && "IntersectionObserver" in window) {
    const linkById = new Map();
    tocLinks.forEach((link) => {
      const id = link.getAttribute("href").slice(1);
      const section = document.getElementById(id);
      if (section) linkById.set(section, link);
    });

    const setActive = (section) => {
      tocLinks.forEach((link) => link.classList.remove("is-active"));
      const link = linkById.get(section);
      if (link) link.classList.add("is-active");
    };

    const spy = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) setActive(entry.target);
        });
      },
      { rootMargin: "-22% 0px -68% 0px", threshold: 0 }
    );

    linkById.forEach((_, section) => spy.observe(section));

    tocLinks.forEach((link) => {
      link.addEventListener("click", () => {
        const id = link.getAttribute("href").slice(1);
        const section = document.getElementById(id);
        if (section) setActive(section);
      });
    });
  }
})();
