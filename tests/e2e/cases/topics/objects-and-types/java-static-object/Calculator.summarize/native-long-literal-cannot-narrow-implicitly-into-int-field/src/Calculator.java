class Amount {
    int code = 65L;
}

class Calculator {
    static int summarize() {
        return new Amount().code;
    }
}
