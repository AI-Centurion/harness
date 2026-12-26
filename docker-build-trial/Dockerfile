FROM alpine:3.22
ARG GREETING=hello
RUN sleep 15 && echo "$GREETING" > /greeting
CMD ["cat", "/greeting"]
