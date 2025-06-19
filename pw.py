import random
import string

def generate_password(length=8):
    if length < 4:
        raise ValueError("Password length should be at least 4 characters")

    # Character sets
    lowercase = string.ascii_lowercase
    uppercase = string.ascii_uppercase
    digits = string.digits

    # Ensure at least one from each type
    password = [
        random.choice(lowercase),
        random.choice(uppercase),
        random.choice(digits)
    ]

    # Fill the rest with mixed characters
    all_chars = lowercase + uppercase + digits
    password += random.choices(all_chars, k=length - len(password))

    # Shuffle to prevent predictable positions
    random.shuffle(password)

    return ''.join(password)

# Example usage
for i in range(11):
    print("Generated password:", generate_password(12))
