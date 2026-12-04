class Amount {
    char code = 'A';
}

class Calculator {
    static int summarize(int value) {
        Amount amount = new Amount();
        return value + amount.code;
    }
}
