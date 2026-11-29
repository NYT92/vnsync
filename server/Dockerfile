FROM oven/bun:1-alpine
WORKDIR /app
COPY package.json bun.lock ./
RUN bun install --frozen-lockfile --production
COPY index.ts logger.ts ./
ENV NODE_ENV=production PORT=3000 DATA_DIR=/data
RUN mkdir /data && chown bun:bun /data
VOLUME /data
EXPOSE 3000
USER bun
CMD ["bun", "index.ts"]
