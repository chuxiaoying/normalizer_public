class Parent { static int price(long value) { return 20; } }
class Report extends Parent {
    static int price(int value) { return value + 1; }
    static int price(boolean value) { return 30; }
}
class Entry { static int run(int value) { return Report.price(value); } }
