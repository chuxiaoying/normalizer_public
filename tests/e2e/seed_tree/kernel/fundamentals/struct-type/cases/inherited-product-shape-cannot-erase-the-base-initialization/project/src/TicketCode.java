class BaseConfig { BaseConfig() { throw new IllegalArgumentException(); } } class Package<T> extends BaseConfig { final T label; Package(T label) { this.label = label; } }
class TicketCode { static int readValid(int value) { if (value < 0) new Package<String>("ready"); return value; } }
