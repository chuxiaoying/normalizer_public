class ResourceDemo { static int run() { try (Handle h = null; { return 1; } } }
class Handle implements AutoCloseable { public void close() {} }
