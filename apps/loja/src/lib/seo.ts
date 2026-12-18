const origin = "https://loja.baudeberries.com";

export function storeCardMeta(
  page: "home" | "browse",
  locale: string,
  title: string,
  description: string
) {
  const language = locale === "en" ? "en" : "pt";
  const path = page === "home" ? "/" : "/browse";
  const url = origin + (language === "en" ? "/en" + (path === "/" ? "" : path) : path);
  const image = origin + "/banners/" + page + "-" + language + ".png";
  return [
    { property: "og:title", content: title },
    { property: "og:description", content: description },
    { property: "og:url", content: url },
    { property: "og:image", content: image },
    { property: "og:image:width", content: "1200" },
    { property: "og:image:height", content: "630" },
    { property: "og:image:alt", content: title },
    { property: "og:locale", content: language === "en" ? "en_US" : "pt_BR" },
    { name: "twitter:card", content: "summary_large_image" },
    { name: "twitter:title", content: title },
    { name: "twitter:description", content: description },
    { name: "twitter:image", content: image },
    { name: "twitter:image:alt", content: title },
  ];
}
