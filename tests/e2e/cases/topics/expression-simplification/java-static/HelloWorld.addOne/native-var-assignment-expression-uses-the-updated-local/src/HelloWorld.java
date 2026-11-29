class HelloWorld {
    static int addOne(int value) {
        int next = 0;
        var inferred = (next = 7);
        return inferred + next;
    }
}
