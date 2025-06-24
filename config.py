class Config:
    # Basic Flask Configuration
    SECRET_KEY = "REDACTED"
    
    # PostgreSQL Database Configuration
    # SQLALCHEMY_DATABASE_URI = 'postgresql://db_user:db_password@db_host:5432/db_name'
    # SQLALCHEMY_DATABASE_URI = 'postgresql://db_user:db_password@db_host:5432/db_name'
    SQLALCHEMY_DATABASE_URI = 'postgresql://db_user:db_password@db_host:5432/db_name'
    # SQLALCHEMY_DATABASE_URI = 'postgresql://db_user:db_password@db_host:5432/db_name'
    SQLALCHEMY_TRACK_MODIFICATIONS = False
    
    # Session Configuration
    PERMANENT_SESSION_LIFETIME = 3600  # 1 hour
    
    # Konfigurasi Gmail SMTP
    MAIL_SERVER = 'smtp.gmail.com'
    MAIL_PORT = 587
    MAIL_USE_TLS = True
    MAIL_USERNAME = 'mail@example.com'         # Email kamu
    MAIL_PASSWORD = 'REDACTED'          # App password dari Google
    MAIL_DEFAULT_SENDER = 'mail@example.com'

class DevelopmentConfig(Config):
    DEBUG = True
    SQLALCHEMY_ECHO = True  # Log SQL queries in development

class ProductionConfig(Config):
    DEBUG = False
    SQLALCHEMY_ECHO = False

class TestingConfig(Config):
    TESTING = True
    SQLALCHEMY_DATABASE_URI = 'sqlite:///:memory:'


