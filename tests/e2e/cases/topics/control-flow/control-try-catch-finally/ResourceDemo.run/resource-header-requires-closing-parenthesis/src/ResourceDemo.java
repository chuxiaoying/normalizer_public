class ResourceDemo { static int run() { try (Handle h = new Handle() { return 1; } } }
class Handle implements AutoCloseable { public void close() {} }
