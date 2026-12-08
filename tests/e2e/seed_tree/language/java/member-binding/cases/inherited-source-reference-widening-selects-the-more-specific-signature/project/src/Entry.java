class Base {}
class Box extends Base {}
class Parent {
    public int price(Base box) { return 3; }
}
class Counter extends Parent {
    public int price(Object box) { return 20; }
}
class Entry {
    static int run() {
        Box value = new Box();
        return new Counter().price(value);
    }
}
