class HelloWorld {
    static int addOne(int value) {
        var xs = new int[]{value, 3};
        var saved = xs[0];
        return saved + xs.length;
    }
}
