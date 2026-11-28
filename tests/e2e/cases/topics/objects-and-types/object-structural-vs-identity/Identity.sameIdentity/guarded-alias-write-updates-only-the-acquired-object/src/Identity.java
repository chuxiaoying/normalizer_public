class Box {
    int value;
}

class Identity {
    static boolean sameIdentity(boolean chooseFirst) {
        Box first = new Box();
        Box second = new Box();
        Box receiver = chooseFirst ? first : second;
        receiver.value = 1;
        return first.value == 1;
    }
}
