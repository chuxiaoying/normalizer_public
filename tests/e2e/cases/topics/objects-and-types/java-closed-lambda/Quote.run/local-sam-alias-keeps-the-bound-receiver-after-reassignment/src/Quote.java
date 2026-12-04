interface Fee { int apply(int units); }
class Offset {
    final int base;
    Offset(int base) { this.base = base; }
    int add(int units) { return units + base; }
}
class Quote {
    static int run(int units) {
        Offset receiver = new Offset(1);
        Fee original = receiver::add;
        receiver = new Offset(8);
        Fee alias = original;
        return alias.apply(units);
    }
}
