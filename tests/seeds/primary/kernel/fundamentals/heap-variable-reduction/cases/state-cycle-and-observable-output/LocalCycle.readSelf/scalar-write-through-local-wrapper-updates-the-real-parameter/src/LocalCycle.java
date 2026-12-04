class Offset { int value; }
class Link { Offset current; }
class LocalCycle {
    static int readSelf(Offset input) {
        Link link = new Link();
        link.current = input;
        Offset alias = link.current;
        alias.value = 8;
        return input.value;
    }
}
