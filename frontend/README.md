# Frontend

The TypeScript frontend of aws-dashboard, built with TanStack Start, React Aria
Components and Tailwind CSS.

Run these commands from this directory inside `nix develop`:

```bash
pnpm install  # install dependencies
pnpm dev      # start the development server on http://localhost:17232
pnpm build    # build for production
pnpm test     # run tests
pnpm lint     # check types
```

`VITE_GRAPHQL_URL` sets the GraphQL endpoint used by the browser. It is read by
`pnpm dev` and `pnpm build`, and defaults to `http://localhost:17231/graphql`.

Routes are files in `src/routes`. The router plugin generates
`src/routeTree.gen.ts` from them; do not edit it.

See the [project README](../README.md) and the [documentation](../docs/README.md)
for setup and architecture.
