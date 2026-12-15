# Community roadmap

This roadmap records the announced direction for the community website. The first public version has shipped; all other initiatives are plans, not available features. No delivery dates have been set, and the order groups areas of work rather than defining a schedule.

## Shipped

- [x] **Bilingual community website.** Introduces the community and admins, with a public roadmap and version history.

## Next steps

- [ ] **Public social reading.** Visitors will be able to browse posts without signing in.
- [ ] **Accounts and participation.** Signing in with Google or GitHub will allow people to publish and participate in the social network. Profile, moderation, reporting, and removal rules still need to be defined.
- [ ] **Project publishing.** Create a space to showcase members' games and other projects, with simple publishing and Markdown content. Until a tool exists, material may be sent to Bruno for manual publication.
- [ ] **Game and asset store.** Let developers publish games and assets at no publishing cost, set a price or offer an item for free, and accept voluntary contributions from users. The publishing experience should be quick, inspired by itch.io.
- [ ] **File storage.** Plan an initial Cloudflare R2 integration and a possible future migration to Amazon S3. The final provider, operating costs, limits, and file policy are still to be decided.
- [ ] **Customizable pages.** Evaluate Markdown and embedded HTML/CSS for social posts and store product pages. The scope of HTML/CSS and safeguards against unsafe content must be defined before implementation.
- [ ] **Publishing dashboard.** Build an area where each developer can manage their posts, projects, products, and publications.
- [ ] **Weekly compilation.** Bruno will be the sole editor, bringing together the week's news, updates, and releases.
- [ ] **Podcast.** Produce episodes connected to the compilation and, eventually, gameplays and developer interviews.

## Principles and open questions

- The social network will be publicly readable; publishing and interacting will require Google or GitHub authentication.
- The store will not charge to publish. Pricing, donations, and any payment processing costs still need definition, along with payments, payouts, taxes, refunds, and disputes.
- The itch.io reference describes the desired speed; it does not imply a partnership, copied features, or equivalent fees and services.
- User-supplied HTML and CSS can introduce security risks. The level of customization and content limits will be decided before this feature is available.
- Login, socials, storage, payments, and user-generated content will need specific privacy, security, moderation, copyright, and operational decisions before launch.
- The software in this repository is licensed under GNU AGPL version 3. Operators of a modified version over a network must offer its corresponding source code to users of that version, as described in section 13. This license does not automatically grant rights to users' games, assets, brands, or content.
- The future store will be for profit. Net revenue will be reinvested in the group's game jams, site maintenance, and operating costs, including taxes, domain, servers, and file storage. Fees, cost reporting, and operating costs will be detailed before launch.
- Pix donations at this stage are for purchasing the project's permanent domain. Pix key (email): **bruno.soarxz@gmail.com**. Bank: **Nubank**. Recipient: **Bruno Soares da Silva**.
- No dates have been promised. Scope, technology, and sequence may change as the community grows and decisions are worked out.
