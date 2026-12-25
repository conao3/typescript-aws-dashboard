FROM node:26-slim AS builder

RUN npm install -g pnpm@12.9.0

WORKDIR /app

COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile

COPY . .

ARG VITE_GRAPHQL_URL=http://localhost:17231/graphql
ENV VITE_GRAPHQL_URL=$VITE_GRAPHQL_URL

RUN pnpm build

FROM node:26-slim

WORKDIR /app

COPY --from=builder /app/dist /app/dist
COPY --from=builder /app/node_modules /app/node_modules
COPY --from=builder /app/package.json /app/package.json

ENV NODE_ENV=production
ENV PORT=17232

EXPOSE 17232

CMD ["node_modules/.bin/srvx", "serve", "--prod", "--entry", "dist/server/server.js", "--static", "../client"]
