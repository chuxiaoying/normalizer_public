class Config { int offset = 19; }
class Reader { final Config config; Reader(Config config) { this.config = config; } int read() { return config.offset; } }
class Beans { static final Reader ENTRY = new Reader(new Config()); }
