// Material Mic website: language, theme and the reveal-on-scroll. No libraries.
(function () {
  var root = document.documentElement;
  function get(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }
  function put(k, v) { try { localStorage.setItem(k, v); } catch (e) {} }

  // ---- languages: the page is written in English; others are listed here ----
  var T = {
    pt: {
      nav_how: "Como funciona", nav_features: "Recursos", nav_download: "Baixar", nav_faq: "Dúvidas",
      kicker: "Grátis e de código aberto",
      h1a: "Seu celular agora é o", h1b: "microfone do seu PC.",
      lead: "Sem fio, criptografado e sem configuração: pareie uma vez com um QR code e fale no Discord, no OBS ou em qualquer jogo.",
      dl_win: "Baixar para Windows", dl_and: "Baixar para Android",
      fine: "Beta. Precisa de Windows 10/11 e Android 11 ou mais novo, no mesmo Wi-Fi.",
      c_wifi: "Wi-Fi, sem digitar IP", c_enc: "Criptografado", c_light: "4 MB no PC", c_free: "Sem anúncios, sem conta",
      how_k: "Simples", how_h: "Três passos. Só isso.",
      how_p: "O Material Mic envia o microfone do celular pelo seu Wi-Fi até o PC, onde ele aparece como um microfone normal.",
      n_phone: "Seu celular", n_phone2: "App Material Mic", n_wifi: "Wi-Fi, criptografado", n_pc: "Seu PC", n_pc2: "Receptor Material Mic",
      n_mic: "como microfone", n_apps: "Discord, OBS, jogos", n_apps2: "Escolha “CABLE Output”",
      s1h: "Instale", s1p: "Abra o instalador no Windows e instale o app Android no celular. Leva cerca de um minuto.",
      s2h: "Pareie uma vez", s2p: "No celular, toque em Escanear QR code e aponte para o código do app do PC. Depois disso, eles se acham sozinhos.",
      s3h: "Fale", s3p: "No Discord, no OBS ou no jogo, escolha “CABLE Output” como microfone. Toque no microfone do celular, ou clique no celular no PC.",
      f_k: "Por que é legal", f_h: "Feito para simplesmente funcionar.",
      f1h: "Sem endereço IP", f1p: "PC e celular se acham no Wi-Fi e reconectam sozinhos, começando por qualquer um dos lados.",
      f2h: "Privado por padrão", f2p: "Áudio e configurações vão criptografados (AES-256) entre os dois. Sem nuvem e sem conta: nada sai da sua rede.",
      f3h: "Leve no PC", f3p: "Um app nativo pequeno na bandeja. Sem navegador embutido e quase sem uso de processador.",
      f4h: "Uma voz melhor", f4p: "Supressão de ruído, equalizador, compressor, gate e volume automático, com vozes prontas e as suas.",
      f5h: "Estável", f5p: "Continua com a tela apagada, reconecta sozinho e se recupera se a saída de áudio parar.",
      f6h: "Simples ou avançado", f6p: "Comece com um botão e algumas vozes prontas. Quando quiser mais, abra o equalizador e as outras ferramentas. Celular e PC mostram os mesmos controles e ficam sincronizados.",
      d_k: "Baixe", d_h: "Baixe o Material Mic", d_p: "Dois arquivos pequenos, um para cada aparelho. Sempre a versão mais recente.",
      d_wreq: "Windows 10 ou 11, 64 bits", d_w1: "Instalador de cerca de 3 MB, sem precisar de administrador", d_w2: "Atalho no menu Iniciar e início com o Windows se quiser", d_w3: "Oferece configurar o microfone virtual",
      d_wbtn: "Baixar o instalador", d_wport: ".exe portátil", d_wstrong: "Com isolamento forte (experimental, 18 MB)",
      d_areq: "Android 11 ou mais novo", d_a1: "APK pequeno, de cerca de 3 MB", d_a2: "Continua funcionando com a tela apagada", d_a3: "As atualizações instalam por cima da versão antiga",
      d_abtn: "Baixar o APK", d_all: "Todas as versões", d_sums: "Checksums",
      h1t: "O Windows diz “editor desconhecido”?", h1p: "O app ainda não tem assinatura paga. Escolha Mais informações e depois Executar assim mesmo. O código é público e cada build é feito pelo GitHub Actions.",
      h2t: "Sobre o microfone virtual", h2p: "Ele usa o VB-CABLE, da VB-Audio, que é donationware: grátis para uso pessoal, e uso profissional ou comercial precisa de licença da VB-Audio. O Material Mic não o inclui, só baixa o pacote oficial quando você pede.",
      q_k: "Dúvidas", q_h: "Bom saber",
      q1: "Precisa de internet?", a1: "Não. O celular e o PC só precisam estar na mesma rede Wi-Fi. Nada passa pela internet nem por servidor.",
      q2: "É seguro?", a2: "O pareamento usa troca de chaves, e o áudio e os controles são criptografados com AES-256-GCM. Um código de 6 dígitos (ou um QR code de uso único) impede que alguém se coloque no meio. O código é aberto para qualquer um conferir.",
      q3: "Por que preciso do VB-CABLE?", a3: "O Windows só aceita drivers de áudio assinados pela Microsoft. O VB-CABLE é um cabo de áudio virtual já assinado: o Material Mic toca a voz do celular nele, e os seus apps ouvem a outra ponta como microfone. O instalador e o app podem baixá-lo para você.",
      q4: "Funciona por USB ou Bluetooth?", a4: "Ainda não, por enquanto só Wi-Fi. O USB é a próxima ideia. iPhone, macOS e Linux também não são suportados.",
      q5: "Gasta bateria?", a5: "Só grava enquanto está conectado ao PC, num serviço leve em primeiro plano, e envia um fluxo pequeno e comprimido, então gasta pouca bateria e pouco dado.",
      q6: "É grátis mesmo?", a6: "Sim. É código aberto, com licença Apache 2.0, sem anúncios e sem conta. Se gostar, uma estrela no GitHub ajuda.",
      made: "Feito por AndrewMB", f_lic: "Licenças de terceiros"
    }
  };
  var nodes = document.querySelectorAll("[data-t]");
  var en = {};
  nodes.forEach(function (n) { en[n.getAttribute("data-t")] = n.textContent; });
  function setLang(l) {
    var dict = T[l] || null;
    nodes.forEach(function (n) {
      var k = n.getAttribute("data-t");
      n.textContent = (dict && dict[k]) || en[k];
    });
    root.lang = dict ? l : "en";
    document.querySelectorAll("[data-lang]").forEach(function (b) {
      b.setAttribute("aria-pressed", String(b.getAttribute("data-lang") === (dict ? l : "en")));
    });
    put("mm-lang", l);
  }
  document.querySelectorAll("[data-lang]").forEach(function (b) {
    b.addEventListener("click", function () { setLang(b.getAttribute("data-lang")); });
  });
  var saved = get("mm-lang");
  var want = saved || ((navigator.language || "").toLowerCase().indexOf("pt") === 0 ? "pt" : "en");
  if (want !== "en") setLang(want);

  // ---- theme: follows the system until the button is used ----
  var th = get("mm-theme");
  if (th === "dark" || th === "light") root.setAttribute("data-theme", th);
  var btn = document.getElementById("theme");
  if (btn) btn.addEventListener("click", function () {
    var dark = root.getAttribute("data-theme") === "dark" ||
      (!root.getAttribute("data-theme") && window.matchMedia("(prefers-color-scheme: dark)").matches);
    var next = dark ? "light" : "dark";
    root.setAttribute("data-theme", next);
    put("mm-theme", next);
  });

  // ---- show things as they come into view ----
  var items = document.querySelectorAll(".rise");
  if (!("IntersectionObserver" in window) || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    items.forEach(function (e) { e.classList.add("in"); });
  } else {
    var io = new IntersectionObserver(function (es) {
      es.forEach(function (e) { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } });
    }, { rootMargin: "0px 0px -8% 0px" });
    items.forEach(function (e, i) { e.style.transitionDelay = (i % 3) * 70 + "ms"; io.observe(e); });
  }
})();
