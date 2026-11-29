class Box {
    int add(int x) { return x + 1; }
}
class HelloWorld {
    static int addOne(int x) {
        var box = new Box();
        return box.add(x);
    }
}
