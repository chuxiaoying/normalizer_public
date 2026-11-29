class Counter {
    int score(int value) { return value + 5; }
}
class HelloWorld {
    static class CounterRef {
        static int score(int value) { return value + 10; }
    }
    static int addOne(int value) {
        var CounterRef = new Counter();
        return CounterRef.score(value);
    }
}
