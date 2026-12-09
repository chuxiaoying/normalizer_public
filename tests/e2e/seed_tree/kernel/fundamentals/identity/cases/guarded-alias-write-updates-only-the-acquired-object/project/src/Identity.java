class Box {
    int value;
}

class Identity {
    static int sameIdentity(boolean chooseFirst) {
        Box first = new Box();
        Box second = new Box();
        Box receiver = chooseFirst ? first : second;
        receiver.value = 1;
        return 10 * first.value + second.value;
    }
}
