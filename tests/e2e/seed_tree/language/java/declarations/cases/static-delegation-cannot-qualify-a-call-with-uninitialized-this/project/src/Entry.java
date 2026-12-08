class Base {
    int total;
    Base(int total) { this.total = total; }
}
class Formula {
    static int adjust(int units) { return units + 2; }
}
class Child extends Base {
    Child(int units) { super(this.adjust(units)); }
    static int adjust(int units) { return units + 2; }
}
class Entry {
    static int run(int units) { return new Child(units).total; }
}
