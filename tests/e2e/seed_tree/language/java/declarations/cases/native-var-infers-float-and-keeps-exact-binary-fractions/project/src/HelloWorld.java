class HelloWorld {
    static float addOne(int value) {
        var amount = 1.25F;
        return finish(amount);
    }

    static float finish(float amount) { return amount + 0.5F; }
    static float finish(double amount) { return 9F; }
}
