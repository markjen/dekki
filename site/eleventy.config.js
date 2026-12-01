// Eleventy configuration for the Dekki public info site.
//
// Content model:
// - Hand-written pages live in src/ as Markdown with front matter.
// - How-to-play and legal pages are generated at build time by
//   scripts/build-content.mjs from ../docs/rules/*.md and
//   ../docs/legal/*.md into src/generated/ (git-ignored). The build
//   fails if any of the four rules files is missing, so the site can
//   never publish rules that drift from the pinned variants.
// - The site uses no JavaScript at all: plain HTML + CSS.

export default function (eleventyConfig) {
  // Generated content lives in src/generated/, which is git-ignored (it is
  // rebuilt on every build). Eleventy honors .gitignore by default, which
  // would silently drop those pages — opt out.
  eleventyConfig.setUseGitIgnore(false);

  eleventyConfig.addPassthroughCopy({ "src/assets": "assets" });
  eleventyConfig.addPassthroughCopy({ "src/robots.txt": "robots.txt" });

  return {
    dir: {
      input: "src",
      output: "_site",
    },
    markdownTemplateEngine: "liquid",
    htmlTemplateEngine: "njk",
  };
}
