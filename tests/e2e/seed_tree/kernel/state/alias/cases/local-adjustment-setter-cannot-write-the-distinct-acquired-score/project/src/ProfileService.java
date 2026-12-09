import normalizer.intrinsics.N;

class Profile {
    int score;
    int adjustment;

    void writeScore(int input) {
        score = input;
    }

    int readScore() {
        return score;
    }
}

class ProfileService {
    @N.External
    private final ProfileClient client;

    ProfileService(ProfileClient client) {
        this.client = client;
    }

    int score(int accountId) {
        Profile local = new Profile();
        Profile acquired = client.fetch(accountId);
        local.writeScore(accountId);
        return acquired.score - local.readScore();
    }
}

class ProfileClient {
    native Profile fetch(int accountId) throws ProfileUnavailable;
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
